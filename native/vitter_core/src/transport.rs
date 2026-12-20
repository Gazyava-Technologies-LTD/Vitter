//! Async TCP transport + Viber Fake-TLS record framing + SecureChannel encryption.
//!
//! Verified against `Viber.exe` 29.9.2 (`sub_141379280`, `sub_141379560`, `sub_14137ADF0`).

use std::time::{SystemTime, UNIX_EPOCH};

use rand::RngCore;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::codec::{CodecError, PacketHeader};
use crate::crypto::{CryptoError, SecureChannel};

pub const DEFAULT_SN_HOST: &str = "aloha46.viber.com";
/// Port 443 uses Viber's Fake-TLS framing; port 5242 uses raw Viber framing.
pub const DEFAULT_SN_PORT: u16 = 443;
pub const FALLBACK_SN_PORT: u16 = 5242;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("codec error: {0}")]
    Codec(#[from] CodecError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("connection closed by peer")]
    Closed,
    #[error("invalid fake-TLS record: {0}")]
    InvalidFakeTls(String),
}

/// Wraps a payload in Viber's Fake-TLS record sequence (`sub_141379280`).
///
/// - Packet 0: TLS 1.2 ClientHello carrying `payload` inside SessionTicket ext `0x0023` (`sub_14137A870`).
/// - Packet 1: ChangeCipherSpec + Handshake `0x42` (`sub_141379A00`).
/// - Packet 2+: ApplicationData `17 03 01` (`sub_141379D80`).
pub fn wrap_fake_tls(tx_index: u64, payload: &[u8]) -> Vec<u8> {
    let mut rng = rand::thread_rng();
    match tx_index {
        0 => {
            let plen = payload.len();
            let rec_len = (plen + 87) as u16;
            let hs_len = (plen + 83) as u16;
            let ext_total_len = (plen + 4) as u16;
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as u32;

            let mut out = Vec::with_capacity(5 + rec_len as usize);
            // TLS Record header: Handshake (22), TLS 1.0 (03 01)
            out.extend_from_slice(&[0x16, 0x03, 0x01]);
            out.extend_from_slice(&rec_len.to_be_bytes());
            // ClientHello (01), 24-bit length (00 || hs_len_be)
            out.extend_from_slice(&[0x01, 0x00]);
            out.extend_from_slice(&hs_len.to_be_bytes());
            // TLS 1.2 (03 03)
            out.extend_from_slice(&[0x03, 0x03]);
            // Random: 4-byte timestamp + 28 random bytes
            out.extend_from_slice(&now.to_be_bytes());
            let mut rand28 = [0u8; 28];
            rng.fill_bytes(&mut rand28);
            out.extend_from_slice(&rand28);
            // Session ID: len 0x20 + 32 random bytes
            out.push(0x20);
            let mut sid32 = [0u8; 32];
            rng.fill_bytes(&mut sid32);
            out.extend_from_slice(&sid32);
            // Cipher suites: 00 06 00 05 00 04 00 9C
            out.extend_from_slice(&[0x00, 0x06, 0x00, 0x05, 0x00, 0x04, 0x00, 0x9C]);
            // Compression methods: 01 00
            out.extend_from_slice(&[0x01, 0x00]);
            // Extensions length + SessionTicket (0x0023)
            out.extend_from_slice(&ext_total_len.to_be_bytes());
            out.extend_from_slice(&[0x00, 0x23]);
            out.extend_from_slice(&(plen as u16).to_be_bytes());
            out.extend_from_slice(payload);
            out
        }
        1 => {
            let mut out = Vec::with_capacity(6 + 6 + payload.len());
            // ChangeCipherSpec
            out.extend_from_slice(&[0x14, 0x03, 0x03, 0x00, 0x01, 0x01]);
            // Handshake 0x42
            out.extend_from_slice(&[0x16, 0x03, 0x03]);
            out.extend_from_slice(&((payload.len() + 1) as u16).to_be_bytes());
            out.push(0x42);
            out.extend_from_slice(payload);
            out
        }
        _ => {
            let mut out = Vec::with_capacity(5 + payload.len());
            out.extend_from_slice(&[0x17, 0x03, 0x01]);
            out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
            out.extend_from_slice(payload);
            out
        }
    }
}

/// Extracts a Viber payload from a single Fake-TLS record body (`sub_14137ADF0`).
/// Returns `Ok(None)` for dummy/ChangeCipherSpec records that should be skipped.
pub fn unwrap_fake_tls_record(rec_type: u8, rec_body: &[u8]) -> Result<Option<Vec<u8>>, TransportError> {
    match rec_type {
        // ApplicationData -> raw payload
        23 => Ok(Some(rec_body.to_vec())),
        // ChangeCipherSpec -> skip
        20 => Ok(None),
        // Handshake
        22 => {
            if rec_body.is_empty() {
                return Ok(None);
            }
            let hs_type = rec_body[0];
            match hs_type {
                // ServerHello (0x02) / Certificate (0x0b) / ServerHelloDone (0x0e) -> skip
                0x02 | 0x0b | 0x0e => Ok(None),
                // NewSessionTicket (0x04): 1 byte (hs_type already at 0) + 3-byte hs_len + 4-byte lifetime + 2-byte ticket_len = offset 10 (`sub_14137B2A0`)
                0x04 => {
                    if rec_body.len() < 10 {
                        return Err(TransportError::InvalidFakeTls("short hs 0x04".into()));
                    }
                    let plen = u16::from_be_bytes([rec_body[8], rec_body[9]]) as usize;
                    if 10 + plen > rec_body.len() {
                        return Err(TransportError::InvalidFakeTls(format!(
                            "hs 0x04 len {} > {}",
                            plen,
                            rec_body.len() - 10
                        )));
                    }
                    Ok(Some(rec_body[10..10 + plen].to_vec()))
                }
                // Custom handshake 0x42: payload is rec_body[1..]
                0x42 => Ok(Some(rec_body[1..].to_vec())),
                // ClientHello (0x01): locate extension 0x0023
                0x01 => {
                    if rec_body.len() < 87 {
                        return Err(TransportError::InvalidFakeTls("short hs 0x01".into()));
                    }
                    // Scan for 00 23 extension after fixed fields
                    let sid_len = rec_body[38] as usize;
                    let mut p = 39 + sid_len;
                    if p + 2 > rec_body.len() {
                        return Err(TransportError::InvalidFakeTls("bad sid_len".into()));
                    }
                    let cs_len = u16::from_be_bytes([rec_body[p], rec_body[p + 1]]) as usize;
                    p += 2 + cs_len;
                    if p + 1 > rec_body.len() {
                        return Err(TransportError::InvalidFakeTls("bad cs_len".into()));
                    }
                    let comp_len = rec_body[p] as usize;
                    p += 1 + comp_len;
                    if p + 2 > rec_body.len() {
                        return Err(TransportError::InvalidFakeTls("missing exts".into()));
                    }
                    p += 2; // total ext len
                    while p + 4 <= rec_body.len() {
                        let ext_type = u16::from_be_bytes([rec_body[p], rec_body[p + 1]]);
                        let ext_len = u16::from_be_bytes([rec_body[p + 2], rec_body[p + 3]]) as usize;
                        p += 4;
                        if p + ext_len > rec_body.len() {
                            break;
                        }
                        if ext_type == 0x0023 {
                            return Ok(Some(rec_body[p..p + ext_len].to_vec()));
                        }
                        p += ext_len;
                    }
                    Ok(None)
                }
                _ => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

/// Live Viber SN TCP connection with Fake-TLS (port 443) or raw framing (port 5242)
/// and optional SecureChannel cipher.
pub struct SnConnection {
    stream: TcpStream,
    use_fake_tls: bool,
    tx_count: u64,
    pub channel: SecureChannel,
    pub encrypted: bool,
    pub cid: u32,
    next_seq: u32,
    /// Raw TCP bytes awaiting complete Fake-TLS record reassembly (keeps `recv_packet` 100% cancel-safe).
    raw_rx_buf: Vec<u8>,
    /// Buffered inner bytes when multiple Viber packets arrive inside one TLS record
    /// or one Viber packet spans multiple TCP reads.
    rx_accum: Vec<u8>,
}

impl SnConnection {
    pub async fn connect(
        host: &str,
        port: u16,
        channel: SecureChannel,
    ) -> Result<Self, TransportError> {
        let stream = TcpStream::connect((host, port)).await?;
        let _ = stream.set_nodelay(true);
        Ok(Self {
            stream,
            use_fake_tls: port == 443,
            tx_count: 0,
            channel,
            encrypted: false,
            cid: 0,
            next_seq: 1,
            raw_rx_buf: Vec::new(),
            rx_accum: Vec::new(),
        })
    }

    pub fn alloc_seq(&mut self) -> u32 {
        let s = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        s
    }

    pub fn enable_encryption(&mut self) {
        self.encrypted = true;
    }

    /// Sends a Viber packet (encodes header, optionally encrypts with SecureChannel, wraps in Fake-TLS).
    pub async fn send_packet(
        &mut self,
        opcode: u16,
        seq: u32,
        flags: u32,
        body: &[u8],
    ) -> Result<(), TransportError> {
        let hdr = PacketHeader::new(self.cid, opcode, seq, flags, body.len());
        let raw_pkt = hdr.try_encode_packet(body)?;

        let payload = if self.encrypted {
            self.channel.encrypt_packet(&raw_pkt)?
        } else {
            raw_pkt
        };

        let wire = if self.use_fake_tls {
            let w = wrap_fake_tls(self.tx_count, &payload);
            self.tx_count += 1;
            w
        } else {
            self.tx_count += 1;
            payload
        };
        self.stream.write_all(&wire).await?;
        self.stream.flush().await?;
        Ok(())
    }

    /// Reads the next complete Viber packet (header + body) from the SN connection.
    ///
    /// 100% cancel-safe for `tokio::select!`: uses only `stream.read()` into a temporary buffer
    /// and reassembles TLS records from `raw_rx_buf`, so dropping the future mid-read never
    /// discards partial bytes or desynchronizes framing.
    pub async fn recv_packet(&mut self) -> Result<(PacketHeader, Vec<u8>), TransportError> {
        loop {
            if let Some(frame) = self.try_extract_frame()? {
                let raw_pkt = if self.encrypted {
                    self.channel.decrypt_packet(&frame)?
                } else {
                    frame
                };
                let (hdr, body) = PacketHeader::decode_packet(&raw_pkt)?;
                return Ok((hdr, body.to_vec()));
            }

            if self.use_fake_tls && self.drain_fake_tls_records()? {
                continue;
            }

            let mut chunk = [0u8; 8192];
            let n = self.stream.read(&mut chunk).await?;
            if n == 0 {
                return Err(TransportError::Closed);
            }
            if self.use_fake_tls {
                self.raw_rx_buf.extend_from_slice(&chunk[..n]);
            } else {
                self.rx_accum.extend_from_slice(&chunk[..n]);
            }
        }
    }

    fn drain_fake_tls_records(&mut self) -> Result<bool, TransportError> {
        let mut progressed = false;
        while self.raw_rx_buf.len() >= 5 {
            let rec_type = self.raw_rx_buf[0];
            let rec_len = u16::from_be_bytes([self.raw_rx_buf[3], self.raw_rx_buf[4]]) as usize;
            if self.raw_rx_buf.len() < 5 + rec_len {
                break;
            }
            let rec_body: Vec<u8> = self.raw_rx_buf.drain(..5 + rec_len).skip(5).collect();
            if let Some(payload) = unwrap_fake_tls_record(rec_type, &rec_body)? {
                self.rx_accum.extend_from_slice(&payload);
                progressed = true;
            }
        }
        Ok(progressed)
    }

    fn try_extract_frame(&mut self) -> Result<Option<Vec<u8>>, TransportError> {
        if self.rx_accum.len() < 2 {
            return Ok(None);
        }
        // Both plaintext packets (`u16_le(total_len)`) and encrypted SecureChannel frames
        // (`hdr = u16_le(wire_len) || u32_le(counter)`) begin with a 2-byte little-endian total length!
        let frame_len = u16::from_le_bytes([self.rx_accum[0], self.rx_accum[1]]) as usize;
        if frame_len < 6 {
            return Err(TransportError::InvalidFakeTls(format!(
                "invalid inner frame len {frame_len}"
            )));
        }
        if self.rx_accum.len() < frame_len {
            return Ok(None);
        }
        let frame: Vec<u8> = self.rx_accum.drain(..frame_len).collect();
        Ok(Some(frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_tls_wrap_unwrap_roundtrip() {
        let payload = b"viber-sn-packet-bytes-1234567890";
        for idx in 0..4u64 {
            let wire = wrap_fake_tls(idx, payload);
            // Parse all TLS records in wire
            let mut p = 0;
            let mut extracted = Vec::new();
            while p < wire.len() {
                let rec_type = wire[p];
                let rec_len = u16::from_be_bytes([wire[p + 3], wire[p + 4]]) as usize;
                let rec_body = &wire[p + 5..p + 5 + rec_len];
                if let Some(chunk) = unwrap_fake_tls_record(rec_type, rec_body).unwrap() {
                    extracted.extend_from_slice(&chunk);
                }
                p += 5 + rec_len;
            }
            assert_eq!(extracted, payload, "mismatch on tx_index={idx}");
        }
    }
}
