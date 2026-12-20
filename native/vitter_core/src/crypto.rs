//! Cryptographic primitives for the Viber Desktop protocol (v29.9.2).
//!
//! Verified against `Viber.exe` 29.9.2:
//! - Root KDF: `sub_1410121D0`, `sub_141163EC0`, `sub_14115D2C0`
//! - Per-packet AES-256-CTR + HMAC-SHA256: `sub_14133AD60`/`sub_14133B190` (TX),
//!   `sub_14133D480`/`sub_14133D8F0` (RX)
//! - QR X25519 + SHA256 + HMAC-SHA256 + Salsa20: `sub_141178C40`, `sub_141178900`

use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes256;
use aes_gcm::{aead::Aead, Aes256Gcm, Nonce as GcmNonce};
use base64::engine::general_purpose::STANDARD as B64_STD;
use base64::Engine;
use hmac::{Hmac, Mac};
use rand::RngCore;
use salsa20::cipher::{KeyIvInit, StreamCipher};
use salsa20::Salsa20;
use sha2::{Digest, Sha256};
use thiserror::Error;
use x25519_dalek::{PublicKey, StaticSecret};

type HmacSha256 = Hmac<Sha256>;

/// Hardcoded 32-byte static HMAC key from `Viber.exe` (`unk_144C63D68`).
pub const STATIC_HMAC_KEY: [u8; 32] = [
    0x94, 0xfe, 0x84, 0xd2, 0xc9, 0x76, 0xe1, 0x2c, 0x5b, 0x40, 0xc8, 0xed, 0x8e, 0x0d, 0x33,
    0x89, 0x12, 0x6c, 0x6f, 0x15, 0x83, 0xab, 0x90, 0x44, 0xf2, 0x86, 0x02, 0xc1, 0xe6, 0x64,
    0x64, 0xe9,
];

/// Pre-registration placeholder `user_key` (`xmmword_144F7EA00`).
pub const PREREG_USER_KEY: [u8; 32] = [0x55u8; 32];

/// Salsa20 8-byte nonces for secondary QR pairing (`sub_141178900`).
pub const QR_SALSA_NONCE_RX: &[u8; 8] = b"hTWZKT3E";
pub const QR_SALSA_NONCE_TX: &[u8; 8] = b"Ah9L2x74";

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("ciphertext too short: {0} bytes")]
    TooShort(usize),
    #[error("packet too large for wire framing: {0} bytes")]
    PacketTooLarge(usize),
    #[error("HMAC verification failed")]
    InvalidMac,
    #[error("replayed or out-of-order transport frame counter {got} (last {last})")]
    ReplayedFrame { got: u32, last: u32 },
    #[error("AES-GCM decryption failed")]
    GcmFailed,
    #[error("invalid hex key length: expected {expected}, got {got}")]
    InvalidKeyLen { expected: usize, got: usize },
    #[error("hex decode error: {0}")]
    HexError(#[from] hex::FromHexError),
}

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

pub fn hmac_sha256_u32(key: &[u8], label: u32) -> [u8; 32] {
    hmac_sha256(key, &label.to_le_bytes())
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let res = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&res);
    out
}

/// Generates a random 20-byte UDID.
pub fn generate_udid() -> [u8; 20] {
    let mut udid = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut udid);
    udid
}

/// Decodes a 40-char hex UDID string into 20 bytes (`sub_140258D30`).
pub fn decode_udid_hex(hex_str: &str) -> Result<[u8; 20], CryptoError> {
    let bytes = hex::decode(hex_str.trim())?;
    if bytes.len() != 20 {
        return Err(CryptoError::InvalidKeyLen {
            expected: 20,
            got: bytes.len(),
        });
    }
    let mut out = [0u8; 20];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Decodes a 64-char hex DeviceKey string into 32 bytes (`sub_140258F00`).
pub fn decode_device_key_hex(hex_str: &str) -> Result<[u8; 32], CryptoError> {
    let trimmed = hex_str.trim();
    if trimmed.is_empty() {
        return Ok(PREREG_USER_KEY);
    }
    let bytes = hex::decode(trimmed)?;
    if bytes.len() != 32 {
        return Err(CryptoError::InvalidKeyLen {
            expected: 32,
            got: bytes.len(),
        });
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// SecureChannel transport cryptographic state (`sti::SecureChannel<AES<256>, SHA2<256>>`).
#[derive(Debug, Clone)]
pub struct SecureChannel {
    pub root_key: [u8; 32],
    pub challenge_hmac_key: [u8; 32],
    pub master_secret: [u8; 32],
    pub reconnect_hmac_key: [u8; 32],
    pub tx_aes_key: [u8; 32],
    pub rx_aes_key: [u8; 32],
    pub tx_hmac_key: [u8; 32],
    pub rx_hmac_key: [u8; 32],
    pub tx_counter: u32,
    pub rx_counter: u32,
    pub rx_seen: bool,
    pub session_ready: bool,
}

impl SecureChannel {
    /// Initializes root_key and challenge_hmac_key (`sub_1410121D0`, `sub_141163EC0`).
    /// If `user_key` is all zeros, substitutes `PREREG_USER_KEY` (`0x55 * 32`).
    pub fn new(udid: &[u8; 20], user_key: &[u8; 32]) -> Self {
        let effective_key = if user_key.iter().all(|&b| b == 0) {
            PREREG_USER_KEY
        } else {
            *user_key
        };
        let mut material = [0u8; 52];
        material[..20].copy_from_slice(udid);
        material[20..].copy_from_slice(&effective_key);

        let root_key = hmac_sha256(&STATIC_HMAC_KEY, &material);
        let challenge_hmac_key = hmac_sha256_u32(&root_key, 46);

        Self {
            root_key,
            challenge_hmac_key,
            master_secret: [0u8; 32],
            reconnect_hmac_key: [0u8; 32],
            tx_aes_key: [0u8; 32],
            rx_aes_key: [0u8; 32],
            tx_hmac_key: [0u8; 32],
            rx_hmac_key: [0u8; 32],
            tx_counter: 0,
            rx_counter: 0,
            rx_seen: false,
            session_ready: false,
        }
    }

    /// Computes `CLoginResponseMsg.mac[32]` (`sub_141145490` + `sub_14115A4E0` + `sub_141164170`):
    /// `HMAC_SHA256(challenge_hmac_key, udid[20] || protocol_ver(u16) || system_type(u16) || app_ver_packed(u16) || 1u8 || challenge[32])`
    pub fn compute_login_response_mac(
        &self,
        udid: &[u8; 20],
        protocol_ver: u16,
        system_type: u16,
        app_ver_packed: u16,
        login_byte: u8,
        challenge: &[u8; 32],
    ) -> [u8; 32] {
        let mut msg = [0u8; 59];
        msg[0..20].copy_from_slice(udid);
        msg[20..22].copy_from_slice(&protocol_ver.to_le_bytes());
        msg[22..24].copy_from_slice(&system_type.to_le_bytes());
        msg[24..26].copy_from_slice(&app_ver_packed.to_le_bytes());
        msg[26] = login_byte;
        msg[27..59].copy_from_slice(challenge);
        hmac_sha256(&self.challenge_hmac_key, &msg)
    }

    /// Derives transport session keys from `CLoginChallengeMsg.challenge[32]` (`sub_14115D2C0`).
    pub fn derive_session_keys(&mut self, challenge: &[u8; 32]) {
        self.master_secret = hmac_sha256(&self.root_key, challenge);
        self.reconnect_hmac_key = hmac_sha256_u32(&self.master_secret, 47);
        self.tx_aes_key = hmac_sha256_u32(&self.master_secret, 42);
        self.rx_aes_key = hmac_sha256_u32(&self.master_secret, 43);
        self.tx_hmac_key = hmac_sha256_u32(&self.master_secret, 44);
        self.rx_hmac_key = hmac_sha256_u32(&self.master_secret, 45);
        self.tx_counter = 0;
        self.rx_counter = 0;
        self.rx_seen = false;
        self.session_ready = true;
    }

    /// Applies Viber's AES-256-CTR keystream in-place (`sub_14133B190` / `sub_14133D8F0`).
    /// Block `i = 0, 1, ...` uses counter block `[u32_le(pkt_counter), u32_le(i + 1), 0u64]`.
    fn apply_aes_ctr(key: &[u8; 32], pkt_counter: u32, data: &mut [u8]) {
        let cipher = Aes256::new(key.into());
        let mut block_idx: u32 = 1;
        for chunk in data.chunks_mut(16) {
            let mut iv = [0u8; 16];
            iv[0..4].copy_from_slice(&pkt_counter.to_le_bytes());
            iv[4..8].copy_from_slice(&block_idx.to_le_bytes());
            let mut ks = aes::Block::from(iv);
            cipher.encrypt_block(&mut ks);
            for (b, k) in chunk.iter_mut().zip(ks.iter()) {
                *b ^= *k;
            }
            block_idx = block_idx.wrapping_add(1);
        }
    }

    /// Encrypts a full Viber packet (including its 2-byte length prefix) using `CSecureEncoder2`.
    /// Strips the leading 2 bytes (`pt = full_packet[2..]`), computes MAC, encrypts `mac || pt`,
    /// and returns `hdr[6] || enc_body` ready for fake-TLS wrapping.
    pub fn encrypt_packet(&mut self, full_packet: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if full_packet.len() < 20 {
            return Err(CryptoError::TooShort(full_packet.len()));
        }
        let pt = &full_packet[2..];
        let wire_len = u16::try_from(pt.len().saturating_add(38))
            .map_err(|_| CryptoError::PacketTooLarge(pt.len().saturating_add(38)))?;
        self.tx_counter = self.tx_counter.wrapping_add(1);
        let counter = self.tx_counter;

        let mut hdr = [0u8; 6];
        hdr[0..2].copy_from_slice(&wire_len.to_le_bytes());
        hdr[2..6].copy_from_slice(&counter.to_le_bytes());

        let mut mac_input = Vec::with_capacity(6 + pt.len());
        mac_input.extend_from_slice(&hdr);
        mac_input.extend_from_slice(pt);
        let mac = hmac_sha256(&self.tx_hmac_key, &mac_input);

        let mut body = Vec::with_capacity(32 + pt.len());
        body.extend_from_slice(&mac);
        body.extend_from_slice(pt);
        Self::apply_aes_ctr(&self.tx_aes_key, counter, &mut body);

        let mut out = Vec::with_capacity(6 + body.len());
        out.extend_from_slice(&hdr);
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// Decrypts a `CSecureDecoder2` wire frame (`hdr[6] || enc(mac[32] || pt)`).
    /// Enforces monotonic `rx_counter` replay protection, verifies HMAC-SHA256 in constant time,
    /// and returns a complete 20-byte-header Viber packet (`u16_le(2 + pt.len) || pt`).
    pub fn decrypt_packet(&mut self, wire_frame: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if wire_frame.len() < 38 {
            return Err(CryptoError::TooShort(wire_frame.len()));
        }
        let hdr = &wire_frame[0..6];
        let declared_wire_len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
        if declared_wire_len < 38 || declared_wire_len > wire_frame.len() {
            return Err(CryptoError::TooShort(wire_frame.len()));
        }
        let counter = u32::from_le_bytes([hdr[2], hdr[3], hdr[4], hdr[5]]);
        if self.rx_seen && counter <= self.rx_counter {
            return Err(CryptoError::ReplayedFrame {
                got: counter,
                last: self.rx_counter,
            });
        }
        let mut body = wire_frame[6..declared_wire_len].to_vec();
        Self::apply_aes_ctr(&self.rx_aes_key, counter, &mut body);

        let rx_mac = &body[0..32];
        let pt = &body[32..];

        let mut mac_input = Vec::with_capacity(6 + pt.len());
        mac_input.extend_from_slice(hdr);
        mac_input.extend_from_slice(pt);
        let expected_mac = hmac_sha256(&self.rx_hmac_key, &mac_input);

        // Constant-time comparison (must pass BEFORE advancing rx_counter!)
        let mut diff = 0u8;
        for (a, b) in rx_mac.iter().zip(expected_mac.iter()) {
            diff |= a ^ b;
        }
        if diff != 0 {
            return Err(CryptoError::InvalidMac);
        }
        self.rx_counter = counter;
        self.rx_seen = true;

        let total_len = u16::try_from(2 + pt.len())
            .map_err(|_| CryptoError::PacketTooLarge(2 + pt.len()))?;
        let mut full_pkt = Vec::with_capacity(2 + pt.len());
        full_pkt.extend_from_slice(&total_len.to_le_bytes());
        full_pkt.extend_from_slice(pt);
        Ok(full_pkt)
    }
}

/// X25519 keypair for secondary QR pairing (`sub_141178C40` / `sub_141178900`).
pub struct QrKeyPair {
    secret: StaticSecret,
    public: PublicKey,
}

impl QrKeyPair {
    pub fn generate() -> Self {
        let mut raw = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut raw);
        // Clamp matches sub_141178C40 explicitly (StaticSecret also clamps internally).
        raw[0] &= 0xF8;
        raw[31] = (raw[31] & 0x3F) | 0x40;
        let secret = StaticSecret::from(raw);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn from_secret_bytes(raw: [u8; 32]) -> Self {
        let secret = StaticSecret::from(raw);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    /// Encodes the 32-byte public key with Viber's custom Base64 alphabet:
    /// `+` -> `-`, `/` -> `_`, `=` -> `.` (`sub_141178C40`).
    pub fn public_key_viber_b64(&self) -> String {
        let std = B64_STD.encode(self.public.as_bytes());
        std.replace('+', "-").replace('/', "_").replace('=', ".")
    }

    pub fn public_bytes(&self) -> [u8; 32] {
        *self.public.as_bytes()
    }

    pub fn secret_bytes(&self) -> [u8; 32] {
        self.secret.to_bytes()
    }

    /// Decrypts a QR X25519 + SHA256 + HMAC-SHA256 + Salsa20 blob with an explicit 8-byte nonce:
    /// `blob = [ephemeral_pub: 32][ciphertext: N][mac: 32]`
    pub fn decrypt_with_nonce(
        &self,
        blob: &[u8],
        nonce: &[u8; 8],
    ) -> Result<Vec<u8>, CryptoError> {
        if blob.len() < 65 {
            return Err(CryptoError::TooShort(blob.len()));
        }
        let mut ephem_bytes = [0u8; 32];
        ephem_bytes.copy_from_slice(&blob[0..32]);
        let ciphertext = &blob[32..blob.len() - 32];
        let mac = &blob[blob.len() - 32..];

        let ephem_pub = PublicKey::from(ephem_bytes);
        let shared = self.secret.diffie_hellman(&ephem_pub);
        let sym_key = sha256(shared.as_bytes());

        let expected_mac = hmac_sha256(&sym_key, ciphertext);
        let mut diff = 0u8;
        for (a, b) in mac.iter().zip(expected_mac.iter()) {
            diff |= a ^ b;
        }
        if diff != 0 {
            return Err(CryptoError::InvalidMac);
        }

        let mut plain = ciphertext.to_vec();
        let mut cipher = Salsa20::new(&sym_key.into(), nonce.into());
        cipher.apply_keystream(&mut plain);
        Ok(plain)
    }

    /// Decrypts `CSecureActivationCodeReceiveMsg.encrypted_blob` (opcode 296, `sub_141178900`):
    /// uses `QR_SALSA_NONCE_RX` (`"hTWZKT3E"`).
    pub fn decrypt_activation_blob(&self, blob: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.decrypt_with_nonce(blob, QR_SALSA_NONCE_RX)
    }

    /// Encrypts outgoing QR payload (opcode 289) using `QR_SALSA_NONCE_TX`.
    pub fn encrypt_qr_payload(
        peer_public: &[u8; 32],
        plaintext: &[u8],
    ) -> Vec<u8> {
        let ephem = Self::generate();
        let peer_pub = PublicKey::from(*peer_public);
        let shared = ephem.secret.diffie_hellman(&peer_pub);
        let sym_key = sha256(shared.as_bytes());

        let mut ciphertext = plaintext.to_vec();
        let mut cipher = Salsa20::new(&sym_key.into(), QR_SALSA_NONCE_TX.into());
        cipher.apply_keystream(&mut ciphertext);

        let mac = hmac_sha256(&sym_key, &ciphertext);
        let mut out = Vec::with_capacity(32 + ciphertext.len() + 32);
        out.extend_from_slice(ephem.public.as_bytes());
        out.extend_from_slice(&ciphertext);
        out.extend_from_slice(&mac);
        out
    }
}

/// AES-256-GCM decrypt helper for E2EE / `CSyncDataToMyDevicesMsg`.
pub fn aes256_gcm_decrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Result<Vec<u8>, CryptoError> {
    let cipher = Aes256Gcm::new(key.into());
    let mut combined = Vec::with_capacity(ciphertext.len() + 16);
    combined.extend_from_slice(ciphertext);
    combined.extend_from_slice(tag);
    cipher
        .decrypt(GcmNonce::from_slice(nonce), combined.as_ref())
        .map_err(|_| CryptoError::GcmFailed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::PacketHeader;

    #[test]
    fn secure_channel_encrypt_decrypt_roundtrip() {
        let udid = [0x11u8; 20];
        let challenge = [0xABu8; 32];
        let mut client = SecureChannel::new(&udid, &PREREG_USER_KEY);
        client.derive_session_keys(&challenge);

        // Simulate peer with swapped tx/rx keys
        let mut server = client.clone();
        std::mem::swap(&mut server.tx_aes_key, &mut server.rx_aes_key);
        std::mem::swap(&mut server.tx_hmac_key, &mut server.rx_hmac_key);

        let pkt = PacketHeader::new(1234, 6, 1, 0, 4).encode_packet(&[1, 2, 3, 4]);
        let wire = client.encrypt_packet(&pkt).unwrap();
        assert_eq!(wire.len(), (pkt.len() - 2) + 38);

        let dec = server.decrypt_packet(&wire).unwrap();
        let (hdr, body) = PacketHeader::decode_packet(&dec).unwrap();
        assert_eq!(hdr.length as usize, dec.len());
        assert_eq!(hdr.cid, 1234);
        assert_eq!(hdr.opcode, 6);
        assert_eq!(body, &[1, 2, 3, 4]);

        // Replaying the exact same frame must be rejected
        assert!(matches!(
            server.decrypt_packet(&wire),
            Err(CryptoError::ReplayedFrame { got: 1, last: 1 })
        ));

        // Forged high-counter frame with invalid MAC must NOT advance rx_counter
        let mut forged = wire.clone();
        forged[2..6].copy_from_slice(&999_999u32.to_le_bytes());
        assert!(matches!(
            server.decrypt_packet(&forged),
            Err(CryptoError::InvalidMac)
        ));
        assert_eq!(server.rx_counter, 1);

        // Next legitimate frame (counter = 2) still decrypts normally
        let pkt2 = PacketHeader::new(1234, 7, 2, 0, 2).encode_packet(&[9, 8]);
        let wire2 = client.encrypt_packet(&pkt2).unwrap();
        let dec2 = server.decrypt_packet(&wire2).unwrap();
        let (hdr2, body2) = PacketHeader::decode_packet(&dec2).unwrap();
        assert_eq!(hdr2.opcode, 7);
        assert_eq!(body2, &[9, 8]);
    }

    #[test]
    fn qr_salsa20_roundtrip() {
        let desktop = QrKeyPair::generate();
        let ephem_phone = QrKeyPair::generate();
        let shared = ephem_phone
            .secret
            .diffie_hellman(&PublicKey::from(desktop.public_bytes()));
        let sym_key = sha256(shared.as_bytes());
        let secret_code = b"123456";
        let mut ct = secret_code.to_vec();
        let mut cipher = Salsa20::new(&sym_key.into(), QR_SALSA_NONCE_RX.into());
        cipher.apply_keystream(&mut ct);
        let mac = hmac_sha256(&sym_key, &ct);

        let mut blob = Vec::new();
        blob.extend_from_slice(&ephem_phone.public_bytes());
        blob.extend_from_slice(&ct);
        blob.extend_from_slice(&mac);

        let recovered = desktop.decrypt_activation_blob(&blob).unwrap();
        assert_eq!(recovered, secret_code);
        assert_eq!(desktop.public_key_viber_b64().len(), 44);
        assert!(desktop.public_key_viber_b64().ends_with('.'));
    }
}
