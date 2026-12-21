//! Viber E2EE Double Ratchet, Secret Sync (`291`), SyncData (`483`/`485`) payload crypto,
//! and encrypted media/history archive (`DownloadEP`) decryption.
//!
//! Verified 1:1 against `Viber.exe` 29.9.2:
//! - `CSecureSecretSyncIndMsg (291)` decrypt: `0x141119ff0` -> `0x141178a50` (`hTWZKT3E` Salsa20)
//! - `CEnd2EndRecvStartSessionMsg (305)` same-account init: `0x1410c0870` -> `0x141318270`
//! - Double Ratchet encrypt/decrypt/step: `0x1413185d0`, `0x141318840`, `0x141318af0`, `0x141318c60`
//! - SyncData payload encrypt/decrypt (`0x64617461` = `"data"`): `0x1410e4910`, `0x1410e6a80`, `0x1410ec2e0`
//! - Encrypted file/history archive decrypt (`0x627566666572` = `"buffer"`): `0x1413215c0`, `0x14040cbb0`

use std::collections::HashMap;
use std::path::Path;

use base64::engine::general_purpose::STANDARD as B64_STD;
use base64::Engine;
use rand::RngCore;
use salsa20::cipher::{KeyIvInit, StreamCipher};
use salsa20::Salsa20;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::crypto::{hmac_sha256, sha256, CryptoError, QrKeyPair, QR_SALSA_NONCE_TX};
use crate::keystore;

/// Nonce for `CSyncDataToMyDevicesMsg (483)` / `CSyncDataFromMyOtherDeviceMsg (485)` (`0x1410c853f`).
pub const SYNC_DATA_NONCE: u64 = 0x6461_7461; // "data"
/// Nonce for encrypted media & history archive files (`0x141321889`).
pub const FILE_CRYPTO_NONCE: u64 = 0x0000_6275_6666_6572; // "buffer"
/// Maximum forward jump allowed for `msg_num` within a single ratchet epoch.
pub const MAX_MSG_SKIP: u32 = 2_000;

#[derive(Debug, Error)]
pub enum E2eeError {
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("missing account identity key")]
    NoIdentityKey,
    #[error("unknown prekey for incoming start session")]
    UnknownPrekey,
    #[error("identity public key mismatch in same-account session")]
    IdentityMismatch,
    #[error("invalid ratchet counter (got {got}, expected {expected})")]
    InvalidRatchetNum { got: u32, expected: u32 },
    #[error("message number skip too large (got {got}, max allowed {max_allowed})")]
    MsgNumSkipTooLarge { got: u32, max_allowed: u32 },
    #[error("no ratchet session for peer cid {0}")]
    NoSession(u32),
    #[error("invalid DownloadEP encoding")]
    InvalidDownloadEp,
    #[error("payload MAC mismatch")]
    InvalidTag,
    #[error("E2EE state file corrupted or unreadable: {0}")]
    StateCorrupted(String),
}

pub fn clamp_x25519(mut raw: [u8; 32]) -> [u8; 32] {
    raw[0] &= 0xF8;
    raw[31] = (raw[31] & 0x3F) | 0x40;
    raw
}

pub fn x25519_pub(priv_raw: &[u8; 32]) -> [u8; 32] {
    let secret = StaticSecret::from(clamp_x25519(*priv_raw));
    *PublicKey::from(&secret).as_bytes()
}

pub fn x25519_dh(priv_raw: &[u8; 32], peer_pub: &[u8; 32]) -> [u8; 32] {
    let secret = StaticSecret::from(clamp_x25519(*priv_raw));
    let pub_key = PublicKey::from(*peer_pub);
    *secret.diffie_hellman(&pub_key).as_bytes()
}

/// Decrypts the 32-byte Account Identity Private Key from `CSecureSecretSyncIndMsg (291)` (`0x1411791e0`).
/// Unlike `296` (`"hTWZKT3E"`), `291` uses Salsa20 nonce `"Ah9L2x74"` (`0x141179323`).
/// Accepts either the raw 96-byte blob `[eph_pub(32) || ct(32) || hmac(32)]` or a `u16`/`u32`
/// length-prefixed wrapper (e.g. 98 bytes = `u16(96) + 96B`).
pub fn decrypt_secret_sync_291(qr_priv: &[u8; 32], raw_blob: &[u8]) -> Result<[u8; 32], E2eeError> {
    let qr = QrKeyPair::from_secret_bytes(*qr_priv);
    let candidates: [&[u8]; 3] = [
        raw_blob,
        if raw_blob.len() >= 2 { &raw_blob[2..] } else { &[] },
        if raw_blob.len() >= 4 { &raw_blob[4..] } else { &[] },
    ];
    for cand in candidates {
        if cand.len() >= 65 {
            if let Ok(plain) = qr.decrypt_with_nonce(cand, QR_SALSA_NONCE_TX) {
                if plain.len() >= 32 {
                    let mut out = [0u8; 32];
                    out.copy_from_slice(&plain[..32]);
                    return Ok(out);
                }
            }
        }
    }
    Err(E2eeError::Crypto(CryptoError::InvalidMac))
}

/// Encrypts a Viber E2EE payload (`0x1410e4910` -> `0x1410ec2e0`):
/// `h = SHA256(key[16])`, `ct = Salsa20(HMAC(h, "key"), nonce_u64_le) ^ pt`,
/// `tag = HMAC(HMAC(h, "sig"), ct)[0..16]`.
pub fn encrypt_viber_payload(key: &[u8; 16], plaintext: &[u8], nonce_u64: u64) -> (Vec<u8>, [u8; 16]) {
    let h = sha256(key);
    let enc_key = hmac_sha256(&h, b"key");
    let mac_key = hmac_sha256(&h, b"sig");

    let mut ct = plaintext.to_vec();
    let nonce = nonce_u64.to_le_bytes();
    let mut cipher = Salsa20::new(&enc_key.into(), &nonce.into());
    cipher.apply_keystream(&mut ct);

    let full_mac = hmac_sha256(&mac_key, &ct);
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&full_mac[..16]);
    (ct, tag)
}

/// Decrypts a Viber E2EE payload (`0x1410e6a80` -> `0x1410ec2e0`) and verifies the 16-byte MAC tag.
pub fn decrypt_viber_payload(
    key: &[u8; 16],
    ciphertext: &[u8],
    expected_tag: &[u8; 16],
    nonce_u64: u64,
) -> Result<Vec<u8>, E2eeError> {
    let h = sha256(key);
    let mac_key = hmac_sha256(&h, b"sig");
    let full_mac = hmac_sha256(&mac_key, ciphertext);
    let mut diff = 0u8;
    for (a, b) in expected_tag.iter().zip(full_mac[..16].iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(E2eeError::InvalidTag);
    }

    let enc_key = hmac_sha256(&h, b"key");
    let mut pt = ciphertext.to_vec();
    let nonce = nonce_u64.to_le_bytes();
    let mut cipher = Salsa20::new(&enc_key.into(), &nonce.into());
    cipher.apply_keystream(&mut pt);
    Ok(pt)
}

/// Parses `DownloadEP` Base64 string (`0x14040cbb0`): `flags(u32 LE) || key(16B) || tag(16B)`.
/// Also supports JSON `{"EncryptionKey": ..., "EncryptionTag": ..., "EncryptionFlags": ...}` fallback.
pub fn parse_download_ep(ep: &str) -> Result<(u32, [u8; 16], [u8; 16]), E2eeError> {
    let trimmed = ep.trim();
    if trimmed.is_empty() {
        return Err(E2eeError::InvalidDownloadEp);
    }
    if trimmed.starts_with('{') {
        let v: serde_json::Value =
            serde_json::from_str(trimmed).map_err(|_| E2eeError::InvalidDownloadEp)?;
        let flags = v.get("EncryptionFlags").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let key_b64 = v
            .get("EncryptionKey")
            .and_then(|x| x.as_str())
            .ok_or(E2eeError::InvalidDownloadEp)?;
        let tag_b64 = v
            .get("EncryptionTag")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let kb = B64_STD.decode(key_b64).map_err(|_| E2eeError::InvalidDownloadEp)?;
        if kb.len() < 16 {
            return Err(E2eeError::InvalidDownloadEp);
        }
        let mut key = [0u8; 16];
        key.copy_from_slice(&kb[..16]);
        let mut tag = [0u8; 16];
        if let Ok(tb) = B64_STD.decode(tag_b64) {
            if tb.len() >= 16 {
                tag.copy_from_slice(&tb[..16]);
            }
        }
        return Ok((flags, key, tag));
    }

    let raw = B64_STD
        .decode(trimmed)
        .or_else(|_| {
            // Handle Viber custom base64 alphabet (- _ .) just in case
            let std = trimmed.replace('-', "+").replace('_', "/").replace('.', "=");
            B64_STD.decode(std)
        })
        .map_err(|_| E2eeError::InvalidDownloadEp)?;
    if raw.len() < 36 {
        return Err(E2eeError::InvalidDownloadEp);
    }
    let flags = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let mut key = [0u8; 16];
    key.copy_from_slice(&raw[4..20]);
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&raw[20..36]);
    Ok((flags, key, tag))
}

/// Decrypts and authenticates an encrypted Viber media or history backup archive (`0x1413215c0`).
/// Always verifies the 16-byte HMAC tag in constant time (never skips all-zero tags).
pub fn decrypt_viber_file(
    key: &[u8; 16],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Result<Vec<u8>, E2eeError> {
    decrypt_viber_payload(key, ciphertext, tag, FILE_CRYPTO_NONCE)
}

/// Legacy-only fallback for old Viber CDN attachments whose `enc_params` omitted a MAC tag
/// (`tag == [0u8; 16]`). Callers MUST verify the decrypted output format (e.g. media magic bytes)
/// and log every use; never call this for non-zero MAC failures or history backups.
pub fn decrypt_viber_file_legacy_zero_tag(key: &[u8; 16], ciphertext: &[u8]) -> Vec<u8> {
    let h = sha256(key);
    let enc_key = hmac_sha256(&h, b"key");
    let mut pt = ciphertext.to_vec();
    let nonce = FILE_CRYPTO_NONCE.to_le_bytes();
    let mut cipher = Salsa20::new(&enc_key.into(), &nonce.into());
    cipher.apply_keystream(&mut pt);
    pt
}

/// Encrypts a file for Viber CDN upload (`FILE_CRYPTO_NONCE`) and returns
/// `(ciphertext, key, tag, enc_params_hex)` where `enc_params_hex` is the 34-byte
/// `key[16] || tag[16] || flags(1u16_le)` hex representation.
pub fn encrypt_viber_file(plaintext: &[u8]) -> (Vec<u8>, [u8; 16], [u8; 16], String) {
    let mut key = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut key);
    let (ct, tag) = encrypt_viber_payload(&key, plaintext, FILE_CRYPTO_NONCE);
    let mut ep = Vec::with_capacity(34);
    ep.extend_from_slice(&key);
    ep.extend_from_slice(&tag);
    ep.extend_from_slice(&1u16.to_le_bytes());
    (ct, key, tag, hex::encode(ep))
}

/// Per-device Double Ratchet session (`Viber.exe` `0x141318270` / `0x1413185d0` / `0x141318840`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatchetSession {
    pub peer_cid: u32,
    pub is_initiator: bool,
    pub root_key: [u8; 32],
    pub chain_key: [u8; 32],
    pub prev_chain_key: [u8; 32],
    pub my_ratchet_priv: [u8; 32],
    pub peer_ratchet_pub: [u8; 32],
    pub ratchet_num: u32,
    pub msg_num: u32,
    pub token: u64,
    #[serde(default)]
    pub old_chain_keys: HashMap<u32, [u8; 32]>,
    #[serde(default)]
    pub max_recv_msg_num: HashMap<u32, u32>,
}

impl RatchetSession {
    /// Initializes a responder session from `CEnd2EndRecvStartSessionMsg (305)` (`0x141318270`).
    #[allow(clippy::too_many_arguments)]
    pub fn init_from_305(
        peer_cid: u32,
        token: u64,
        my_id_priv: &[u8; 32],
        peer_id_pub: &[u8; 32],
        prekey_priv1: &[u8; 32],
        prekey_priv2: &[u8; 32],
        peer_eph1: &[u8; 32],
        peer_eph2: &[u8; 32],
    ) -> Self {
        let dh1 = x25519_dh(prekey_priv1, peer_id_pub);
        let dh2 = x25519_dh(my_id_priv, peer_eph1);
        let dh3 = x25519_dh(prekey_priv1, peer_eph1);

        let mut hasher = Sha256::new();
        hasher.update(dh1);
        hasher.update(dh2);
        hasher.update(dh3);
        let res = hasher.finalize();
        let mut root_key = [0u8; 32];
        root_key.copy_from_slice(&res);

        let mut sess = Self {
            peer_cid,
            is_initiator: false,
            root_key,
            chain_key: [0u8; 32],
            prev_chain_key: [0u8; 32],
            my_ratchet_priv: *prekey_priv2,
            peer_ratchet_pub: [0u8; 32],
            ratchet_num: 0,
            msg_num: 0,
            token,
            old_chain_keys: HashMap::new(),
            max_recv_msg_num: HashMap::new(),
        };
        let _ = sess.step_recv(peer_eph2);
        sess
    }

    fn step_send(&mut self) {
        let parity_inv = (!self.ratchet_num) & 1;
        if (parity_inv != 0) != self.is_initiator {
            return;
        }
        let mut new_priv = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut new_priv);
        self.my_ratchet_priv = new_priv;
        if self.ratchet_num > 0 {
            self.old_chain_keys.insert(self.ratchet_num, self.chain_key);
            if self.old_chain_keys.len() > 64 {
                if let Some(&min_k) = self.old_chain_keys.keys().min() {
                    self.old_chain_keys.remove(&min_k);
                    self.max_recv_msg_num.remove(&min_k);
                }
            }
        }
        self.prev_chain_key = self.chain_key;

        let dh = x25519_dh(&self.my_ratchet_priv, &self.peer_ratchet_pub);
        let tmp = hmac_sha256(&self.root_key, &dh);
        self.root_key = hmac_sha256(&tmp, b"root");
        self.chain_key = hmac_sha256(&tmp, b"mesg");
        self.ratchet_num = self.ratchet_num.wrapping_add(1);
        self.msg_num = 0;
    }

    fn step_recv(&mut self, new_peer_pub: &[u8; 32]) -> Result<(), E2eeError> {
        let parity_inv = (!self.ratchet_num) & 1;
        if (parity_inv != 0) == self.is_initiator {
            return Err(E2eeError::InvalidRatchetNum {
                got: self.ratchet_num.wrapping_add(1),
                expected: self.ratchet_num,
            });
        }
        if self.ratchet_num > 0 {
            self.old_chain_keys.insert(self.ratchet_num, self.chain_key);
            if self.old_chain_keys.len() > 64 {
                if let Some(&min_k) = self.old_chain_keys.keys().min() {
                    self.old_chain_keys.remove(&min_k);
                    self.max_recv_msg_num.remove(&min_k);
                }
            }
        }
        self.prev_chain_key = self.chain_key;
        let dh = x25519_dh(&self.my_ratchet_priv, new_peer_pub);
        let tmp = hmac_sha256(&self.root_key, &dh);
        self.root_key = hmac_sha256(&tmp, b"root");
        self.chain_key = hmac_sha256(&tmp, b"mesg");
        self.ratchet_num = self.ratchet_num.wrapping_add(1);
        self.peer_ratchet_pub = *new_peer_pub;
        Ok(())
    }

    /// Encrypts a 16-byte per-message key into the 56-byte wire `Ratchet` struct (`0x1413185d0`).
    pub fn encrypt_msg_key(&mut self, msg_key: &[u8; 16]) -> [u8; 56] {
        self.step_send();
        let label = if self.is_initiator { b"encA" } else { b"encB" };
        let enc_key = hmac_sha256(&self.chain_key, label);

        let cur_r = self.ratchet_num;
        let cur_m = self.msg_num;
        self.msg_num = self.msg_num.wrapping_add(1);

        let pub_bytes = x25519_pub(&self.my_ratchet_priv);
        let mut ct = *msg_key;
        let nonce = (cur_m as u64).to_le_bytes();
        let mut cipher = Salsa20::new(&enc_key.into(), &nonce.into());
        cipher.apply_keystream(&mut ct);

        let mut out = [0u8; 56];
        out[0..4].copy_from_slice(&cur_r.to_le_bytes());
        out[4..8].copy_from_slice(&cur_m.to_le_bytes());
        out[8..40].copy_from_slice(&pub_bytes);
        out[40..56].copy_from_slice(&ct);
        out
    }

    /// Decrypts a 56-byte wire `Ratchet` struct into the 16-byte per-message key (`0x141318840`).
    pub fn decrypt_msg_key(&mut self, ratchet: &[u8; 56]) -> Result<[u8; 16], E2eeError> {
        let r_num = u32::from_le_bytes([ratchet[0], ratchet[1], ratchet[2], ratchet[3]]);
        let m_num = u32::from_le_bytes([ratchet[4], ratchet[5], ratchet[6], ratchet[7]]);
        let mut peer_pub = [0u8; 32];
        peer_pub.copy_from_slice(&ratchet[8..40]);

        // Bound forward `msg_num` jumps per ratchet epoch (`MAX_MSG_SKIP`).
        let prev_max = self.max_recv_msg_num.get(&r_num).copied().unwrap_or(0);
        let max_allowed = prev_max.saturating_add(MAX_MSG_SKIP);
        if m_num > max_allowed {
            return Err(E2eeError::MsgNumSkipTooLarge {
                got: m_num,
                max_allowed,
            });
        }

        let ck = if r_num == self.ratchet_num {
            self.chain_key
        } else if r_num.wrapping_add(1) == self.ratchet_num {
            self.prev_chain_key
        } else if let Some(&old_ck) = self.old_chain_keys.get(&r_num) {
            old_ck
        } else if r_num == self.ratchet_num.wrapping_add(1) {
            self.step_recv(&peer_pub)?;
            self.chain_key
        } else {
            return Err(E2eeError::InvalidRatchetNum {
                got: r_num,
                expected: self.ratchet_num,
            });
        };

        if m_num > prev_max {
            self.max_recv_msg_num.insert(r_num, m_num);
        }

        // Receiver uses opposite suffix of sender (0x1413188e4: cmp [rdi+0x8c], 0; setne bl; add bl, 'A')
        let label = if self.is_initiator { b"encB" } else { b"encA" };
        let enc_key = hmac_sha256(&ck, label);

        let mut pt = [0u8; 16];
        pt.copy_from_slice(&ratchet[40..56]);
        let nonce = (m_num as u64).to_le_bytes();
        let mut cipher = Salsa20::new(&enc_key.into(), &nonce.into());
        cipher.apply_keystream(&mut pt);
        Ok(pt)
    }
}

/// Maximum number of skipped per-counter group keys retained for out-of-order / reverse-order
/// offline `OP 312` backlogs (Viber SN often delivers queued group messages newest-first).
pub const MAX_GROUP_SKIPPED_KEYS: usize = 512;

/// Symmetric group ratchet key state (`Viber.exe` `0x1410bea70` / `0x1410beb20`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupKeyState {
    pub counter: u32,
    pub chain_key: [u8; 16],
    #[serde(default)]
    pub skipped_keys: HashMap<u32, [u8; 16]>,
}

impl GroupKeyState {
    /// Derives the 16-byte message key for `target_counter` using `HMAC-SHA256(SHA256(k), "ratc")[..16]`.
    /// Caches intermediate keys in `skipped_keys` so reverse-order / out-of-order `OP 312` packets
    /// arriving after a newer counter still decrypt cleanly.
    pub fn derive_key_for(&mut self, target_counter: u32) -> Option<[u8; 16]> {
        if target_counter < self.counter {
            return self.skipped_keys.get(&target_counter).copied();
        }
        if target_counter == self.counter {
            return Some(self.chain_key);
        }
        let steps = target_counter - self.counter;
        if steps > 50_000 {
            return None;
        }
        let mut key = self.chain_key;
        self.skipped_keys.insert(self.counter, key);
        for offset in 1..=steps {
            let h = sha256(&key);
            let next = hmac_sha256(&h, b"ratc");
            key.copy_from_slice(&next[..16]);
            let cur_counter = self.counter + offset;
            if cur_counter < target_counter {
                self.skipped_keys.insert(cur_counter, key);
            }
        }
        while self.skipped_keys.len() > MAX_GROUP_SKIPPED_KEYS {
            if let Some(&min_k) = self.skipped_keys.keys().min() {
                self.skipped_keys.remove(&min_k);
            } else {
                break;
            }
        }
        self.counter = target_counter;
        self.chain_key = key;
        Some(key)
    }
}

/// Persisted E2EE keyring & device ratchet sessions (`e2ee_state.json`, never logged).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct E2eeState {
    pub pending_qr_priv_hex: Option<String>,
    pub account_id_priv_hex: Option<String>,
    /// `hex(pub1)` -> `(hex(priv1), hex(priv2))`
    pub prekeys: HashMap<String, (String, String)>,
    /// `peer_cid` -> active Double Ratchet session (for same-account devices)
    pub own_device_sessions: HashMap<u32, RatchetSession>,
    /// `peer_cid` -> active Double Ratchet session (for remote peers)
    #[serde(default)]
    pub peer_sessions: HashMap<u32, RatchetSession>,
    /// `group_id` -> symmetric group chain key state for `OP 312` (`CEnd2EndRecvSecureGroupMsg`)
    #[serde(default)]
    pub group_keys: HashMap<u64, GroupKeyState>,
}

impl E2eeState {
    /// Loads `e2ee_state.json`, decrypting `VIT1` authenticated envelopes and transparently
    /// migrating legacy plaintext JSON files on disk. If an existing file is corrupted or fails
    /// authentication, backs it up to `<path>.corrupt.<ts>` and returns `Err` instead of silently
    /// discarding keys.
    pub fn load_checked(path: &Path) -> Result<Self, E2eeError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let data_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let raw = std::fs::read(path).map_err(|e| E2eeError::StateCorrupted(e.to_string()))?;
        if raw.is_empty() {
            return Ok(Self::default());
        }
        if keystore::is_sealed_envelope(&raw) {
            let plain = match keystore::unseal_bytes(data_dir, &raw) {
                Ok(p) => p,
                Err(e) => {
                    Self::backup_corrupt_file(path);
                    return Err(E2eeError::StateCorrupted(format!(
                        "envelope authentication failed: {e}"
                    )));
                }
            };
            match serde_json::from_slice::<Self>(&plain) {
                Ok(state) => Ok(state),
                Err(e) => {
                    Self::backup_corrupt_file(path);
                    Err(E2eeError::StateCorrupted(format!(
                        "decrypted JSON parse error: {e}"
                    )))
                }
            }
        } else {
            // Legacy plaintext JSON -> parse and immediately re-seal on disk.
            match serde_json::from_slice::<Self>(&raw) {
                Ok(state) => {
                    state.save(path);
                    Ok(state)
                }
                Err(e) => {
                    Self::backup_corrupt_file(path);
                    Err(E2eeError::StateCorrupted(format!(
                        "legacy JSON parse error: {e}"
                    )))
                }
            }
        }
    }

    fn backup_corrupt_file(path: &Path) {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("e2ee_state.json");
        let backup = path.with_file_name(format!("{file_name}.corrupt.{ts}"));
        let _ = std::fs::copy(path, backup);
    }

    pub fn load(path: &Path) -> Self {
        Self::load_checked(path).unwrap_or_default()
    }

    /// Saves E2EE state encrypted with AES-256-GCM (DPAPI/keyfile master key) and atomic rename.
    pub fn save(&self, path: &Path) {
        let data_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let Ok(json) = serde_json::to_vec(self) else {
            return;
        };
        if let Ok(sealed) = keystore::seal_bytes(data_dir, &json) {
            let _ = keystore::write_file_atomic(path, &sealed);
        }
    }

    pub fn account_id_priv(&self) -> Option<[u8; 32]> {
        let hex_s = self.account_id_priv_hex.as_deref()?;
        let bytes = hex::decode(hex_s).ok()?;
        if bytes.len() != 32 {
            return None;
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        Some(out)
    }

    pub fn account_id_pub(&self) -> Option<[u8; 32]> {
        self.account_id_priv().map(|p| x25519_pub(&p))
    }

    pub fn pending_qr_priv(&self) -> Option<[u8; 32]> {
        let hex_s = self.pending_qr_priv_hex.as_deref()?;
        let bytes = hex::decode(hex_s).ok()?;
        if bytes.len() != 32 {
            return None;
        }
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        Some(out)
    }

    /// Generates and stores `count` X25519 prekey pairs `(pub1 || pub2)` for `TX 301`.
    pub fn generate_prekeys(&mut self, count: usize) -> Vec<[u8; 64]> {
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let mut priv1 = [0u8; 32];
            let mut priv2 = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut priv1);
            rand::thread_rng().fill_bytes(&mut priv2);
            let pub1 = x25519_pub(&priv1);
            let pub2 = x25519_pub(&priv2);
            self.prekeys
                .insert(hex::encode(pub1), (hex::encode(priv1), hex::encode(priv2)));
            let mut item = [0u8; 64];
            item[0..32].copy_from_slice(&pub1);
            item[32..64].copy_from_slice(&pub2);
            out.push(item);
        }
        // Keep map bounded to latest ~200 prekeys
        if self.prekeys.len() > 256 {
            let excess = self.prekeys.len() - 200;
            let keys: Vec<String> = self.prekeys.keys().take(excess).cloned().collect();
            for k in keys {
                self.prekeys.remove(&k);
            }
        }
        out
    }

    pub fn take_prekey(&mut self, pub1: &[u8; 32]) -> Option<([u8; 32], [u8; 32])> {
        let (h1, h2) = self.prekeys.remove(&hex::encode(pub1))?;
        let b1 = hex::decode(h1).ok()?;
        let b2 = hex::decode(h2).ok()?;
        if b1.len() != 32 || b2.len() != 32 {
            return None;
        }
        let mut p1 = [0u8; 32];
        let mut p2 = [0u8; 32];
        p1.copy_from_slice(&b1);
        p2.copy_from_slice(&b2);
        Some((p1, p2))
    }

    /// Handles `CEnd2EndRecvStartSessionMsg (305)` from our own primary phone (`0x1410c0870`)
    /// or from any remote peer (`peer_sessions`). Returns `Ok(is_same_account)`.
    pub fn handle_start_session_305(
        &mut self,
        peer_cid: u32,
        token: u64,
        peer_id_pub: &[u8; 32],
        our_prekey_pub1: &[u8; 32],
        peer_eph1: &[u8; 32],
        peer_eph2: &[u8; 32],
    ) -> Result<bool, E2eeError> {
        let my_id_priv = self.account_id_priv().ok_or(E2eeError::NoIdentityKey)?;
        let my_id_pub = x25519_pub(&my_id_priv);
        let is_own = my_id_pub == *peer_id_pub;
        let (priv1, priv2) = self
            .take_prekey(our_prekey_pub1)
            .ok_or(E2eeError::UnknownPrekey)?;
        let sess = RatchetSession::init_from_305(
            peer_cid,
            token,
            &my_id_priv,
            peer_id_pub,
            &priv1,
            &priv2,
            peer_eph1,
            peer_eph2,
        );
        if is_own {
            self.own_device_sessions.insert(peer_cid, sess);
        } else {
            self.peer_sessions.insert(peer_cid, sess);
        }
        Ok(is_own)
    }

    /// Backwards-compatible wrapper for same-account 305.
    pub fn handle_same_account_305(
        &mut self,
        peer_cid: u32,
        token: u64,
        peer_id_pub: &[u8; 32],
        our_prekey_pub1: &[u8; 32],
        peer_eph1: &[u8; 32],
        peer_eph2: &[u8; 32],
    ) -> Result<(), E2eeError> {
        let is_own = self.handle_start_session_305(
            peer_cid,
            token,
            peer_id_pub,
            our_prekey_pub1,
            peer_eph1,
            peer_eph2,
        )?;
        if !is_own {
            return Err(E2eeError::IdentityMismatch);
        }
        Ok(())
    }

    /// Decrypts a peer or own-device `CEnd2EndRecvSecureMsg (306)` payload and optional thumbnail
    /// atomically (ratchet state is only committed if payload MAC verification succeeds).
    #[allow(clippy::too_many_arguments)]
    pub fn decrypt_peer_306(
        &mut self,
        from_cid: u32,
        is_own_device: bool,
        ratchet: &[u8; 56],
        ciphertext: &[u8],
        tag: &[u8; 16],
        enc_thumb: &[u8],
        thumb_tag: &[u8; 16],
    ) -> Result<(Vec<u8>, Vec<u8>), E2eeError> {
        let sess = if is_own_device {
            self.own_device_sessions
                .get_mut(&from_cid)
                .or_else(|| self.peer_sessions.get_mut(&from_cid))
        } else {
            self.peer_sessions
                .get_mut(&from_cid)
                .or_else(|| self.own_device_sessions.get_mut(&from_cid))
        }
        .ok_or(E2eeError::NoSession(from_cid))?;

        let mut probe = sess.clone();
        let msg_key = probe.decrypt_msg_key(ratchet)?;
        let pt = decrypt_viber_payload(&msg_key, ciphertext, tag, SYNC_DATA_NONCE)?;
        let thumb = if !enc_thumb.is_empty() {
            decrypt_viber_payload(&msg_key, enc_thumb, thumb_tag, SYNC_DATA_NONCE)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        *sess = probe;
        Ok((pt, thumb))
    }

    /// Decrypts a peer or own-device `CEnd2EndRecvSecureMsg` payload using `Ratchet` + `nonce`.
    pub fn decrypt_peer_secure_payload(
        &mut self,
        from_cid: u32,
        ratchet: &[u8; 56],
        ciphertext: &[u8],
        tag: &[u8; 16],
        nonce: u64,
    ) -> Result<Vec<u8>, E2eeError> {
        let sess = self
            .peer_sessions
            .get_mut(&from_cid)
            .or_else(|| self.own_device_sessions.get_mut(&from_cid))
            .ok_or(E2eeError::NoSession(from_cid))?;
        let mut probe = sess.clone();
        let msg_key = probe.decrypt_msg_key(ratchet)?;
        let pt = decrypt_viber_payload(&msg_key, ciphertext, tag, nonce)?;
        *sess = probe;
        Ok(pt)
    }

    /// Decrypts an `OP 312` (`CEnd2EndRecvSecureGroupMsg`) payload and optional thumbnail
    /// using the group's `"ratc"` chain key.
    #[allow(clippy::too_many_arguments)]
    pub fn decrypt_group_312_with_thumb(
        &mut self,
        group_id: u64,
        sender_cid: u32,
        nonce_lo: u32,
        target_counter: u32,
        ciphertext: &[u8],
        tag: &[u8; 16],
        enc_thumb: &[u8],
        thumb_tag: &[u8; 16],
    ) -> Result<(Vec<u8>, Vec<u8>), E2eeError> {
        let gk = self
            .group_keys
            .get_mut(&group_id)
            .ok_or(E2eeError::NoSession(sender_cid))?;
        let mut probe = gk.clone();
        let msg_key = probe
            .derive_key_for(target_counter)
            .ok_or(E2eeError::InvalidRatchetNum {
                got: target_counter,
                expected: gk.counter,
            })?;
        let nonce = ((sender_cid as u64) << 32) | (nonce_lo as u64);
        let pt = decrypt_viber_payload(&msg_key, ciphertext, tag, nonce)?;
        let thumb = if !enc_thumb.is_empty() {
            decrypt_viber_payload(&msg_key, enc_thumb, thumb_tag, nonce).unwrap_or_default()
        } else {
            Vec::new()
        };
        *gk = probe;
        Ok((pt, thumb))
    }

    /// Decrypts an `OP 312` (`CEnd2EndRecvSecureGroupMsg`) payload using the group's `"ratc"` chain key.
    pub fn decrypt_group_312_payload(
        &mut self,
        group_id: u64,
        sender_cid: u32,
        nonce_lo: u32,
        target_counter: u32,
        ciphertext: &[u8],
        tag: &[u8; 16],
    ) -> Result<Vec<u8>, E2eeError> {
        let (pt, _) = self.decrypt_group_312_with_thumb(
            group_id,
            sender_cid,
            nonce_lo,
            target_counter,
            ciphertext,
            tag,
            &[],
            &[0u8; 16],
        )?;
        Ok(pt)
    }

    /// Encrypts a `CSyncDataToMyDevicesMsg (483)` JSON payload for all active own-device sessions.
    /// Returns `None` if no own-device ratchet session is established yet.
    pub fn encrypt_sync_data(
        &mut self,
        plaintext: &[u8],
    ) -> Option<(Vec<u8>, [u8; 16], Vec<(u32, [u8; 56])>)> {
        if self.own_device_sessions.is_empty() {
            return None;
        }
        let mut msg_key = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut msg_key);
        let (ct, tag) = encrypt_viber_payload(&msg_key, plaintext, SYNC_DATA_NONCE);
        let mut rmap = Vec::with_capacity(self.own_device_sessions.len());
        for (&cid, sess) in self.own_device_sessions.iter_mut() {
            rmap.push((cid, sess.encrypt_msg_key(&msg_key)));
        }
        Some((ct, tag, rmap))
    }

    /// Encrypts a 1:1 outgoing payload for an established peer device ratchet session (`peer_cid`),
    /// returning `(ciphertext, auth_tag, 56-byte ratchet header)`.
    /// Compatible with `decrypt_peer_306`.
    pub fn encrypt_peer_message(
        &mut self,
        peer_cid: u32,
        plaintext: &[u8],
        nonce_lo: u32,
    ) -> Option<(Vec<u8>, [u8; 16], [u8; 56])> {
        let sess = self.peer_sessions.get_mut(&peer_cid)?;
        let mut msg_key = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut msg_key);
        let nonce = ((peer_cid as u64) << 32) | (nonce_lo as u64);
        let (ct, tag) = encrypt_viber_payload(&msg_key, plaintext, nonce);
        let ratchet = sess.encrypt_msg_key(&msg_key);
        Some((ct, tag, ratchet))
    }

    /// Encrypts an outgoing group payload using our established symmetric group chain key
    /// for `(group_id, sender_cid)`, advancing the ratchet counter by 1.
    /// Returns `(ciphertext, auth_tag, used_counter)`. Compatible with `decrypt_group_312_payload`.
    pub fn encrypt_group_message(
        &mut self,
        group_id: u64,
        sender_cid: u32,
        plaintext: &[u8],
        nonce_lo: u32,
    ) -> Option<(Vec<u8>, [u8; 16], u32)> {
        let st = self.group_keys.get_mut(&group_id)?;
        let target_counter = st.counter.saturating_add(1);
        let msg_key = st.derive_key_for(target_counter)?;
        let nonce = ((sender_cid as u64) << 32) | (nonce_lo as u64);
        let (ct, tag) = encrypt_viber_payload(&msg_key, plaintext, nonce);
        Some((ct, tag, target_counter))
    }

    /// Decrypts a `CGroupChangedMsg (114)` `SecurityAttributes` payload atomically:
    /// ratchet session state is only committed if payload MAC authentication succeeds.
    pub fn decrypt_group_key_114(
        &mut self,
        group_id: u64,
        from_cid: u32,
        group_ratchet_count: u32,
        ratchet: &[u8; 56],
        encrypted_secret: &[u8],
        message_tag: &[u8; 16],
    ) -> Result<(), E2eeError> {
        let (is_own, mut probe) = if let Some(sess) = self.own_device_sessions.get(&from_cid) {
            (true, sess.clone())
        } else if let Some(sess) = self.peer_sessions.get(&from_cid) {
            (false, sess.clone())
        } else {
            return Err(E2eeError::NoSession(from_cid));
        };
        let msg_key = probe.decrypt_msg_key(ratchet)?;
        let pt = decrypt_viber_payload(&msg_key, encrypted_secret, message_tag, SYNC_DATA_NONCE)?;
        if pt.len() < 16 {
            return Err(E2eeError::InvalidTag);
        }
        let mut chain_key = [0u8; 16];
        chain_key.copy_from_slice(&pt[0..16]);

        // Commit mutated ratchet and new group key only after full verification succeeded.
        if is_own {
            self.own_device_sessions.insert(from_cid, probe);
        } else {
            self.peer_sessions.insert(from_cid, probe);
        }
        self.group_keys.insert(
            group_id,
            GroupKeyState {
                counter: group_ratchet_count,
                chain_key,
                skipped_keys: HashMap::new(),
            },
        );
        Ok(())
    }

    /// Decrypts a `CSyncDataFromMyOtherDeviceMsg (485)` payload atomically:
    /// ratchet session state is only committed if payload MAC authentication succeeds.
    pub fn decrypt_sync_data(
        &mut self,
        from_cid: u32,
        ratchet: &[u8; 56],
        ciphertext: &[u8],
        tag: &[u8; 16],
    ) -> Result<Vec<u8>, E2eeError> {
        let sess = self
            .own_device_sessions
            .get_mut(&from_cid)
            .ok_or(E2eeError::NoSession(from_cid))?;
        let mut probe = sess.clone();
        let msg_key = probe.decrypt_msg_key(ratchet)?;
        let pt = decrypt_viber_payload(&msg_key, ciphertext, tag, SYNC_DATA_NONCE)?;
        *sess = probe;
        Ok(pt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viber_payload_and_file_roundtrip() {
        let key = [0x42u8; 16];
        let msg = br#"{"Action":"Handshake","Type":"SyncHistory"}"#;
        let (ct, tag) = encrypt_viber_payload(&key, msg, SYNC_DATA_NONCE);
        assert_ne!(ct, msg);
        let pt = decrypt_viber_payload(&key, &ct, &tag, SYNC_DATA_NONCE).unwrap();
        assert_eq!(pt, msg);

        let file_plain = b"PK\x03\x04dummy zip content";
        let (fct, ftag) = encrypt_viber_payload(&key, file_plain, FILE_CRYPTO_NONCE);
        let fpt = decrypt_viber_file(&key, &fct, &ftag).unwrap();
        assert_eq!(fpt, file_plain);
    }

    #[test]
    fn download_ep_base64_parses_flags_key_tag() {
        let mut raw = Vec::with_capacity(36);
        raw.extend_from_slice(&3u32.to_le_bytes());
        raw.extend_from_slice(&[0xAAu8; 16]);
        raw.extend_from_slice(&[0xBBu8; 16]);
        let b64 = B64_STD.encode(&raw);
        let (flags, key, tag) = parse_download_ep(&b64).unwrap();
        assert_eq!(flags, 3);
        assert_eq!(key, [0xAAu8; 16]);
        assert_eq!(tag, [0xBBu8; 16]);
    }

    #[test]
    fn secret_sync_291_uses_ah9l2x74_nonce() {
        let desktop_qr = QrKeyPair::generate();
        let account_priv = [0x5Au8; 32];
        let blob96 = QrKeyPair::encrypt_qr_payload(&desktop_qr.public_bytes(), &account_priv);
        assert_eq!(blob96.len(), 96);
        let mut wire98 = Vec::with_capacity(98);
        wire98.extend_from_slice(&96u16.to_le_bytes());
        wire98.extend_from_slice(&blob96);
        let recovered = decrypt_secret_sync_291(&desktop_qr.secret_bytes(), &wire98).unwrap();
        assert_eq!(recovered, account_priv);
    }

    #[test]
    fn double_ratchet_initiator_responder_roundtrip() {
        // Shared account identity key
        let id_priv = [0x11u8; 32];
        let id_pub = x25519_pub(&id_priv);
        // Responder (desktop) prekeys
        let pk1_priv = [0x22u8; 32];
        let pk2_priv = [0x33u8; 32];
        let pk1_pub = x25519_pub(&pk1_priv);
        let pk2_pub = x25519_pub(&pk2_priv);
        // Initiator (phone) ephemerals
        let eph1_priv = [0x44u8; 32];
        let eph2_priv = [0x55u8; 32];
        let eph1_pub = x25519_pub(&eph1_priv);
        let eph2_pub = x25519_pub(&eph2_priv);

        // Responder initializes from 305
        let mut desktop = RatchetSession::init_from_305(
            999,
            12345,
            &id_priv,
            &id_pub,
            &pk1_priv,
            &pk2_priv,
            &eph1_pub,
            &eph2_pub,
        );

        // Initiator computes identical 3DH root_key + initial step_send with eph2_priv -> pk2_pub
        let dh1 = x25519_dh(&id_priv, &pk1_pub);
        let dh2 = x25519_dh(&eph1_priv, &id_pub);
        let dh3 = x25519_dh(&eph1_priv, &pk1_pub);
        let mut h = Sha256::new();
        h.update(dh1);
        h.update(dh2);
        h.update(dh3);
        let mut rk = [0u8; 32];
        rk.copy_from_slice(&h.finalize());
        let dh_step = x25519_dh(&eph2_priv, &pk2_pub);
        let tmp = hmac_sha256(&rk, &dh_step);
        let mut phone = RatchetSession {
            peer_cid: 111,
            is_initiator: true,
            root_key: hmac_sha256(&tmp, b"root"),
            chain_key: hmac_sha256(&tmp, b"mesg"),
            prev_chain_key: [0u8; 32],
            my_ratchet_priv: eph2_priv,
            peer_ratchet_pub: pk2_pub,
            ratchet_num: 1,
            msg_num: 0,
            token: 12345,
            old_chain_keys: HashMap::new(),
            max_recv_msg_num: HashMap::new(),
        };

        // 1. Phone -> Desktop (ratchet 1, msg 0)
        let k1 = [0x77u8; 16];
        let r1 = phone.encrypt_msg_key(&k1);
        assert_eq!(desktop.decrypt_msg_key(&r1).unwrap(), k1);

        // 2. Desktop -> Phone (advances to ratchet 2, msg 0)
        let k2 = [0x88u8; 16];
        let r2 = desktop.encrypt_msg_key(&k2);
        assert_eq!(phone.decrypt_msg_key(&r2).unwrap(), k2);

        // 3. Phone -> Desktop (advances to ratchet 3, msg 0)
        let k3 = [0x99u8; 16];
        let r3 = phone.encrypt_msg_key(&k3);
        assert_eq!(desktop.decrypt_msg_key(&r3).unwrap(), k3);
    }

    #[test]
    fn group_ratc_ratchet_and_312_roundtrip() {
        let mut st = E2eeState::default();
        let initial_key = [0x3Cu8; 16];
        let gid = 6011445439423341087u64;
        st.group_keys.insert(
            gid,
            GroupKeyState {
                counter: 100,
                chain_key: initial_key,
                skipped_keys: HashMap::new(),
            },
        );

        // Encrypt messages 100..=105 in forward order, then deliver in REVERSE order (105..=100)
        // matching Viber SN offline backlog delivery.
        let mut sender = GroupKeyState {
            counter: 100,
            chain_key: initial_key,
            skipped_keys: HashMap::new(),
        };
        let sender_cid = 0x1234_5678u32;
        let nonce_lo = 0x9ABC_DEF0u32;
        let nonce = ((sender_cid as u64) << 32) | (nonce_lo as u64);
        let mut packets = Vec::new();
        for ctr in 100..=105u32 {
            let k = sender.derive_key_for(ctr).expect("derive sender key");
            let plain = format!("group msg #{ctr}").into_bytes();
            let (ct, tag) = encrypt_viber_payload(&k, &plain, nonce);
            packets.push((ctr, plain, ct, tag));
        }

        // Deliver newest first: 105, 104, 103, 102, 101, 100
        for (ctr, expected_plain, ct, tag) in packets.into_iter().rev() {
            let dec = st
                .decrypt_group_312_payload(gid, sender_cid, nonce_lo, ctr, &ct, &tag)
                .unwrap_or_else(|e| panic!("decrypt reverse-order counter {ctr} failed: {e}"));
            assert_eq!(dec, expected_plain);
        }
        assert_eq!(st.group_keys[&gid].counter, 105);
    }

    #[test]
    fn decrypt_group_key_114_and_out_of_order_ratchet_work() {
        let id_priv = [0x11u8; 32];
        let id_pub = x25519_pub(&id_priv);
        let pk1_priv = [0x22u8; 32];
        let pk2_priv = [0x33u8; 32];
        let pk1_pub = x25519_pub(&pk1_priv);
        let pk2_pub = x25519_pub(&pk2_priv);
        let eph1_priv = [0x44u8; 32];
        let eph2_priv = [0x55u8; 32];
        let eph1_pub = x25519_pub(&eph1_priv);
        let eph2_pub = x25519_pub(&eph2_priv);

        let desktop = RatchetSession::init_from_305(
            222,
            1,
            &id_priv,
            &id_pub,
            &pk1_priv,
            &pk2_priv,
            &eph1_pub,
            &eph2_pub,
        );
        let dh1 = x25519_dh(&id_priv, &pk1_pub);
        let dh2 = x25519_dh(&eph1_priv, &id_pub);
        let dh3 = x25519_dh(&eph1_priv, &pk1_pub);
        let mut h = Sha256::new();
        h.update(dh1);
        h.update(dh2);
        h.update(dh3);
        let mut rk = [0u8; 32];
        rk.copy_from_slice(&h.finalize());
        let dh_step = x25519_dh(&eph2_priv, &pk2_pub);
        let tmp = hmac_sha256(&rk, &dh_step);
        let mut phone = RatchetSession {
            peer_cid: 111,
            is_initiator: true,
            root_key: hmac_sha256(&tmp, b"root"),
            chain_key: hmac_sha256(&tmp, b"mesg"),
            prev_chain_key: [0u8; 32],
            my_ratchet_priv: eph2_priv,
            peer_ratchet_pub: pk2_pub,
            ratchet_num: 1,
            msg_num: 0,
            token: 1,
            old_chain_keys: HashMap::new(),
            max_recv_msg_num: HashMap::new(),
        };

        let mut st = E2eeState::default();
        st.own_device_sessions.insert(222, desktop);

        // Phone encrypts OP 114 group key at ratchet 1
        let msg_key_1 = [0xA1u8; 16];
        let ratchet_1 = phone.encrypt_msg_key(&msg_key_1);
        let mut secret_plain = vec![0u8; 52];
        secret_plain[0..16].copy_from_slice(&[0x7Eu8; 16]);
        let (enc_secret, tag) = encrypt_viber_payload(&msg_key_1, &secret_plain, SYNC_DATA_NONCE);

        // Advance session to ratchet 2 (desktop -> phone) and ratchet 3 (phone -> desktop)
        let k2 = [0xB2u8; 16];
        let r2 = st.own_device_sessions.get_mut(&222).unwrap().encrypt_msg_key(&k2);
        assert_eq!(phone.decrypt_msg_key(&r2).unwrap(), k2);
        let k3 = [0xC3u8; 16];
        let r3 = phone.encrypt_msg_key(&k3);
        assert_eq!(st.own_device_sessions.get_mut(&222).unwrap().decrypt_msg_key(&r3).unwrap(), k3);

        // Out-of-order OP 114 from ratchet 1 must still decrypt via old_chain_keys!
        st.decrypt_group_key_114(9999, 222, 4871, &ratchet_1, &enc_secret, &tag)
            .expect("decrypt out-of-order 114");
        assert_eq!(st.group_keys[&9999].counter, 4871);
        assert_eq!(st.group_keys[&9999].chain_key, [0x7Eu8; 16]);

        // Outgoing group message encryption roundtrips through decrypt_group_312_payload
        let mut peer_st = E2eeState::default();
        peer_st.group_keys.insert(9999, st.group_keys[&9999].clone());
        let (gct, gtag, used_ctr) = st
            .encrypt_group_message(9999, 222, b"hello group e2ee", 77)
            .expect("encrypt group");
        assert_eq!(used_ctr, 4872);
        let gpt = peer_st
            .decrypt_group_312_payload(9999, 222, 77, used_ctr, &gct, &gtag)
            .expect("decrypt group");
        assert_eq!(gpt, b"hello group e2ee");
    }

    #[test]
    fn decrypt_viber_file_rejects_zero_tag_and_decrypts_are_atomic() {
        // 1. All-zero forged tag must be rejected by decrypt_viber_file
        let key = [0x42u8; 16];
        let (fct, _ftag) = encrypt_viber_payload(&key, b"secret-media", FILE_CRYPTO_NONCE);
        assert!(matches!(
            decrypt_viber_file(&key, &fct, &[0u8; 16]),
            Err(E2eeError::InvalidTag)
        ));

        // 2. Atomic decrypt_sync_data & decrypt_group_key_114: bad MAC must not advance ratchet
        let id_priv = clamp_x25519([0x11; 32]);
        let id_pub = x25519_pub(&id_priv);
        let pk1_priv = clamp_x25519([0x22; 32]);
        let pk2_priv = clamp_x25519([0x33; 32]);
        let pk1_pub = x25519_pub(&pk1_priv);
        let pk2_pub = x25519_pub(&pk2_priv);
        let eph1_priv = clamp_x25519([0x44; 32]);
        let eph2_priv = clamp_x25519([0x55; 32]);
        let eph1_pub = x25519_pub(&eph1_priv);
        let eph2_pub = x25519_pub(&eph2_priv);

        let desktop = RatchetSession::init_from_305(
            555, 1, &id_priv, &id_pub, &pk1_priv, &pk2_priv, &eph1_pub, &eph2_pub,
        );
        let dh1 = x25519_dh(&id_priv, &pk1_pub);
        let dh2 = x25519_dh(&eph1_priv, &id_pub);
        let dh3 = x25519_dh(&eph1_priv, &pk1_pub);
        let mut h = Sha256::new();
        h.update(dh1);
        h.update(dh2);
        h.update(dh3);
        let mut rk = [0u8; 32];
        rk.copy_from_slice(&h.finalize());
        let dh_r = x25519_dh(&eph2_priv, &pk2_pub);
        let tmp = hmac_sha256(&rk, &dh_r);
        let mut phone = RatchetSession {
            peer_cid: 555,
            is_initiator: true,
            root_key: hmac_sha256(&tmp, b"root"),
            chain_key: hmac_sha256(&tmp, b"mesg"),
            prev_chain_key: [0u8; 32],
            my_ratchet_priv: eph2_priv,
            peer_ratchet_pub: pk2_pub,
            ratchet_num: 1,
            msg_num: 0,
            token: 1,
            old_chain_keys: HashMap::new(),
            max_recv_msg_num: HashMap::new(),
        };

        let mut st = E2eeState::default();
        st.own_device_sessions.insert(555, desktop);

        // Advance phone to ratchet 3 by doing one desktop -> phone turn first
        let d_key = [0xAAu8; 16];
        let d_ratchet = st.own_device_sessions.get_mut(&555).unwrap().encrypt_msg_key(&d_key);
        assert_eq!(phone.decrypt_msg_key(&d_ratchet).unwrap(), d_key);

        // Now desktop is at ratchet 2; phone encrypts ratchet 3
        let p_key = [0xBBu8; 16];
        let p_ratchet = phone.encrypt_msg_key(&p_key);
        let (ct, tag) = encrypt_viber_payload(&p_key, b"valid-sync-payload", SYNC_DATA_NONCE);

        // Corrupted MAC on decrypt_sync_data must fail AND keep desktop at ratchet 2!
        let mut bad_tag = tag;
        bad_tag[0] ^= 0xFF;
        assert!(matches!(
            st.decrypt_sync_data(555, &p_ratchet, &ct, &bad_tag),
            Err(E2eeError::InvalidTag)
        ));
        assert_eq!(st.own_device_sessions[&555].ratchet_num, 2);

        // Corrupted MAC on decrypt_group_key_114 must also keep desktop at ratchet 2!
        assert!(matches!(
            st.decrypt_group_key_114(777, 555, 1, &p_ratchet, &ct, &bad_tag),
            Err(E2eeError::InvalidTag)
        ));
        assert_eq!(st.own_device_sessions[&555].ratchet_num, 2);
        assert!(!st.group_keys.contains_key(&777));

        // Now the genuine packet with valid MAC still decrypts cleanly and advances to ratchet 3!
        let recovered = st.decrypt_sync_data(555, &p_ratchet, &ct, &tag).unwrap();
        assert_eq!(recovered, b"valid-sync-payload");
        assert_eq!(st.own_device_sessions[&555].ratchet_num, 3);

        // Excessive msg_num skip (> MAX_MSG_SKIP) must be rejected
        let mut huge_skip = p_ratchet;
        huge_skip[4..8].copy_from_slice(&(MAX_MSG_SKIP + 100).to_le_bytes());
        assert!(matches!(
            st.own_device_sessions.get_mut(&555).unwrap().decrypt_msg_key(&huge_skip),
            Err(E2eeError::MsgNumSkipTooLarge { .. })
        ));
    }

    #[test]
    fn e2ee_state_encrypts_at_rest_migrates_legacy_and_reports_corruption() {
        let dir = std::env::temp_dir().join(format!(
            "vitter_test_e2ee_state_{}_{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("e2ee_state.json");

        // 1. Save encrypts as VIT1 envelope without leaking private hex
        let mut orig = E2eeState::default();
        orig.account_id_priv_hex = Some("ab".repeat(32));
        orig.save(&path);
        let raw = std::fs::read(&path).unwrap();
        assert!(keystore::is_sealed_envelope(&raw));
        let raw_lossy = String::from_utf8_lossy(&raw);
        assert!(!raw_lossy.contains(&"ab".repeat(16)));

        let loaded = E2eeState::load_checked(&path).unwrap();
        assert_eq!(loaded.account_id_priv_hex, orig.account_id_priv_hex);

        // 2. Legacy plaintext JSON is transparently migrated to encrypted VIT1 on load
        let legacy_json = serde_json::to_vec(&orig).unwrap();
        std::fs::write(&path, &legacy_json).unwrap();
        assert!(!keystore::is_sealed_envelope(&std::fs::read(&path).unwrap()));
        let migrated = E2eeState::load_checked(&path).unwrap();
        assert_eq!(migrated.account_id_priv_hex, orig.account_id_priv_hex);
        assert!(keystore::is_sealed_envelope(&std::fs::read(&path).unwrap()));

        // 3. Corrupted envelope returns Err(StateCorrupted) and creates a backup instead of silent default
        let mut corrupt = std::fs::read(&path).unwrap();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0x55;
        std::fs::write(&path, &corrupt).unwrap();
        assert!(matches!(
            E2eeState::load_checked(&path),
            Err(E2eeError::StateCorrupted(_))
        ));
        let has_backup = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt."));
        assert!(has_backup, "corrupted e2ee_state.json must be backed up");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
