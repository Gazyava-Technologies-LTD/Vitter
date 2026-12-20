//! Universal SimpleRTTI binary codec and 20-byte Viber packet framing.
//!
//! Verified against `Viber.exe` 29.9.2 (`sub_141043150`, `sub_141042820`, `sub_141378400`).

use thiserror::Error;

pub const PACKET_MAGIC: u32 = 0x8003_FFFC;
pub const HEADER_LEN: usize = 20;
pub const MAX_PACKET_LEN: usize = u16::MAX as usize;
pub const MAX_BODY_LEN: usize = MAX_PACKET_LEN - HEADER_LEN;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("unexpected EOF reading {0} bytes")]
    UnexpectedEof(usize),
    #[error("invalid packet magic: 0x{0:08x}")]
    InvalidMagic(u32),
    #[error("packet too short: {0} bytes")]
    PacketTooShort(usize),
    #[error("packet length mismatch: declared {declared}, buffer has {actual}")]
    LengthMismatch { declared: usize, actual: usize },
    #[error("packet too large: {len} bytes (max {max})")]
    PacketTooLarge { len: usize, max: usize },
    #[error("invalid utf-8 string")]
    InvalidUtf8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketHeader {
    pub length: u16,
    pub cid: u32,
    pub magic: u32,
    pub opcode: u16,
    pub seq: u32,
    pub flags: u32,
}

impl PacketHeader {
    pub fn new(cid: u32, opcode: u16, seq: u32, flags: u32, body_len: usize) -> Self {
        let clamped_total = HEADER_LEN.saturating_add(body_len).min(MAX_PACKET_LEN) as u16;
        Self {
            length: clamped_total,
            cid,
            magic: PACKET_MAGIC,
            opcode,
            seq,
            flags,
        }
    }

    pub fn try_encode_packet(&self, body: &[u8]) -> Result<Vec<u8>, CodecError> {
        let total = HEADER_LEN.saturating_add(body.len());
        let total_u16 = u16::try_from(total).map_err(|_| CodecError::PacketTooLarge {
            len: total,
            max: MAX_PACKET_LEN,
        })?;
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&total_u16.to_le_bytes());
        out.extend_from_slice(&self.cid.to_le_bytes());
        out.extend_from_slice(&self.magic.to_le_bytes());
        out.extend_from_slice(&self.opcode.to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(body);
        Ok(out)
    }

    pub fn encode_packet(&self, body: &[u8]) -> Vec<u8> {
        self.try_encode_packet(body)
            .expect("Viber packet exceeds MAX_PACKET_LEN (65535 bytes)")
    }

    /// Parses a full 20-byte header + body frame, validating declared length and route magic.
    ///
    /// Wire layout (`sub_141378400`):
    /// - `0..2`: `u16_le` total packet length
    /// - `2..6`: `u32_le` source route/CID (client->server: client CID; server->client: SN route e.g. `0x8003043A`)
    /// - `6..10`: `u32_le` destination route/CID (client->server: `0x8003FFFC`; server->client: client CID)
    /// - `10..12`: `u16_le` opcode (bit 15 masked off)
    /// - `12..16`: `u32_le` seq
    /// - `16..20`: `u32_le` flags
    pub fn decode_packet(buf: &[u8]) -> Result<(Self, &[u8]), CodecError> {
        if buf.len() < HEADER_LEN {
            return Err(CodecError::PacketTooShort(buf.len()));
        }
        let length = u16::from_le_bytes([buf[0], buf[1]]);
        let declared = length as usize;
        if declared < HEADER_LEN || declared > buf.len() {
            return Err(CodecError::LengthMismatch {
                declared,
                actual: buf.len(),
            });
        }
        let src_id = u32::from_le_bytes([buf[2], buf[3], buf[4], buf[5]]);
        let dst_id = u32::from_le_bytes([buf[6], buf[7], buf[8], buf[9]]);
        let opcode = u16::from_le_bytes([buf[10], buf[11]]) & 0x7FFF;
        let seq = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let flags = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
        let (cid, route_id) = if (src_id & 0x8000_0000) != 0 {
            (dst_id, src_id)
        } else if (dst_id & 0x8000_0000) != 0 {
            (src_id, dst_id)
        } else {
            return Err(CodecError::InvalidMagic(dst_id));
        };
        Ok((
            Self {
                length,
                cid,
                magic: route_id,
                opcode,
                seq,
                flags,
            },
            &buf[HEADER_LEN..declared],
        ))
    }
}

/// Binary writer matching `sti::CSmartBufferStream` / `SimpleRTTI`.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn write_i8(&mut self, v: i8) {
        self.buf.push(v as u8);
    }

    pub fn write_bool(&mut self, v: bool) {
        self.buf.push(if v { 1 } else { 0 });
    }

    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Writes a Viber NUL-terminated string (`u16_le(len + 1)` + utf8 bytes + `0x00`).
    /// Clamps on a UTF-8 char boundary if the input would overflow `u16` wire length.
    /// Matches `sub_14116FFD0` / `sub_140201DD0`.
    pub fn write_string(&mut self, s: &str) {
        let max_bytes = (u16::MAX as usize) - 1;
        let mut end = s.len().min(max_bytes);
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        let bytes = &s.as_bytes()[..end];
        let len_with_nul = (bytes.len() + 1) as u16;
        self.write_u16(len_with_nul);
        self.buf.extend_from_slice(bytes);
        self.buf.push(0);
    }

    /// Writes a raw byte buffer (`u16_le(len)` + raw bytes, no NUL).
    /// Matches `sub_1402039E0` / `sub_141043AB0`.
    pub fn write_bytes_u16(&mut self, data: &[u8]) {
        let slice = &data[..data.len().min(u16::MAX as usize)];
        self.write_u16(slice.len() as u16);
        self.buf.extend_from_slice(slice);
    }

    pub fn write_bytes_u32(&mut self, data: &[u8]) {
        let slice = &data[..data.len().min(u32::MAX as usize)];
        self.write_u32(slice.len() as u32);
        self.buf.extend_from_slice(slice);
    }

    pub fn write_string_array_u16(&mut self, items: &[String]) {
        let slice = &items[..items.len().min(u16::MAX as usize)];
        self.write_u16(slice.len() as u16);
        for item in slice {
            self.write_string(item);
        }
    }

    pub fn write_u64_array_u16(&mut self, items: &[u64]) {
        let slice = &items[..items.len().min(u16::MAX as usize)];
        self.write_u16(slice.len() as u16);
        for &item in slice {
            self.write_u64(item);
        }
    }

    /// Writes an `Extended<T>` block (`u16_le(sub.len)` + `sub`).
    pub fn write_extended<F: FnOnce(&mut Writer)>(&mut self, f: F) {
        let mut sub = Writer::new();
        f(&mut sub);
        let bytes = sub.into_bytes();
        let slice = &bytes[..bytes.len().min(u16::MAX as usize)];
        self.write_u16(slice.len() as u16);
        self.buf.extend_from_slice(slice);
    }
}

/// Binary reader matching `MessageRead` / `SimpleRTTI` (`sub_141043150`).
///
/// Trailing optional fields return defaults when the buffer is exhausted,
/// matching `LABEL_34` in `sub_141043150`.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn is_eof(&self) -> bool {
        self.pos >= self.buf.len()
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn read_exact(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        if self.remaining() < n {
            return Err(CodecError::UnexpectedEof(n));
        }
        let slice = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.read_exact(1)?[0])
    }

    pub fn read_u8_or_default(&mut self) -> u8 {
        self.read_u8().unwrap_or(0)
    }

    pub fn read_i8_or_default(&mut self) -> i8 {
        self.read_u8().unwrap_or(0) as i8
    }

    pub fn read_u16(&mut self) -> Result<u16, CodecError> {
        let b = self.read_exact(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u16_or_default(&mut self) -> u16 {
        self.read_u16().unwrap_or(0)
    }

    pub fn read_u32(&mut self) -> Result<u32, CodecError> {
        let b = self.read_exact(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u32_or_default(&mut self) -> u32 {
        self.read_u32().unwrap_or(0)
    }

    pub fn read_i32_or_default(&mut self) -> i32 {
        self.read_u32().unwrap_or(0) as i32
    }

    pub fn read_u64(&mut self) -> Result<u64, CodecError> {
        let b = self.read_exact(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_u64_or_default(&mut self) -> u64 {
        self.read_u64().unwrap_or(0)
    }

    pub fn read_fixed<const N: usize>(&mut self) -> Result<[u8; N], CodecError> {
        let b = self.read_exact(N)?;
        let mut arr = [0u8; N];
        arr.copy_from_slice(b);
        Ok(arr)
    }

    /// Reads a Viber string (`u16_le` len; trims trailing `\0` if present).
    /// Uses lossy UTF-8 decoding for wire compatibility with legacy Viber clients.
    /// Matches `sub_140201DD0`.
    pub fn read_string(&mut self) -> Result<String, CodecError> {
        let len = self.read_u16()? as usize;
        if len == 0 {
            return Ok(String::new());
        }
        let raw = self.read_exact(len)?;
        let trimmed = match raw.last() {
            Some(0) => &raw[..raw.len() - 1],
            _ => raw,
        };
        Ok(String::from_utf8_lossy(trimmed).into_owned())
    }

    /// Reads a Viber string with strict UTF-8 validation.
    pub fn read_string_strict(&mut self) -> Result<String, CodecError> {
        let len = self.read_u16()? as usize;
        if len == 0 {
            return Ok(String::new());
        }
        let raw = self.read_exact(len)?;
        let trimmed = match raw.last() {
            Some(0) => &raw[..raw.len() - 1],
            _ => raw,
        };
        std::str::from_utf8(trimmed)
            .map(str::to_owned)
            .map_err(|_| CodecError::InvalidUtf8)
    }

    pub fn read_string_or_default(&mut self) -> String {
        if self.remaining() < 2 {
            return String::new();
        }
        self.read_string().unwrap_or_default()
    }

    /// Reads a raw byte buffer (`u16_le` len + raw bytes).
    pub fn read_bytes_u16(&mut self) -> Result<Vec<u8>, CodecError> {
        let len = self.read_u16()? as usize;
        if len == 0 {
            return Ok(Vec::new());
        }
        Ok(self.read_exact(len)?.to_vec())
    }

    pub fn read_bytes_u16_or_default(&mut self) -> Vec<u8> {
        if self.remaining() < 2 {
            return Vec::new();
        }
        self.read_bytes_u16().unwrap_or_default()
    }

    pub fn read_bytes_u32(&mut self) -> Result<Vec<u8>, CodecError> {
        let len = self.read_u32()? as usize;
        if len == 0 {
            return Ok(Vec::new());
        }
        Ok(self.read_exact(len)?.to_vec())
    }

    /// Reads an `Extended<T>` length-prefixed sub-reader (`sub_141041D50`).
    pub fn read_extended(&mut self) -> Result<Reader<'a>, CodecError> {
        let len = self.read_u16()? as usize;
        let sub = self.read_exact(len)?;
        Ok(Reader::new(sub))
    }

    pub fn skip(&mut self, n: usize) {
        self.pos = (self.pos + n).min(self.buf.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_header_roundtrip() {
        let body = b"hello viber";
        let hdr = PacketHeader::new(42, 89, 7, 0, body.len());
        let wire = hdr.encode_packet(body);
        assert_eq!(wire.len(), 20 + body.len());
        let (parsed, parsed_body) = PacketHeader::decode_packet(&wire).unwrap();
        assert_eq!(parsed.cid, 42);
        assert_eq!(parsed.opcode, 89);
        assert_eq!(parsed.seq, 7);
        assert_eq!(parsed_body, body);
    }

    #[test]
    fn string_and_bytes_roundtrip() {
        let mut w = Writer::new();
        w.write_string("hello");
        w.write_string("");
        w.write_bytes_u16(&[1, 2, 3, 4]);
        w.write_extended(|sub| {
            sub.write_u32(0x12345678);
            sub.write_string("inner");
        });

        let bytes = w.into_bytes();
        let mut r = Reader::new(&bytes);
        assert_eq!(r.read_string().unwrap(), "hello");
        assert_eq!(r.read_string().unwrap(), "");
        assert_eq!(r.read_bytes_u16().unwrap(), vec![1, 2, 3, 4]);
        let mut sub = r.read_extended().unwrap();
        assert_eq!(sub.read_u32().unwrap(), 0x12345678);
        assert_eq!(sub.read_string().unwrap(), "inner");
        assert!(r.is_eof());
    }

    #[test]
    fn decode_packet_rejects_short_mismatched_and_invalid_magic() {
        // 1. Header shorter than 20 bytes
        assert!(matches!(
            PacketHeader::decode_packet(&[0u8; 10]),
            Err(CodecError::PacketTooShort(10))
        ));

        // 2. Declared length < HEADER_LEN
        let mut bad_short = PacketHeader::new(1, 6, 1, 0, 0).encode_packet(&[]);
        bad_short[0..2].copy_from_slice(&12u16.to_le_bytes());
        assert!(matches!(
            PacketHeader::decode_packet(&bad_short),
            Err(CodecError::LengthMismatch { declared: 12, actual: 20 })
        ));

        // 3. Declared length > actual buffer length (truncated body)
        let mut truncated = PacketHeader::new(1, 6, 1, 0, 10).encode_packet(&[1u8; 10]);
        truncated.truncate(24);
        assert!(matches!(
            PacketHeader::decode_packet(&truncated),
            Err(CodecError::LengthMismatch { declared: 30, actual: 24 })
        ));

        // 4. Trailing bytes beyond declared length are NOT included in returned body
        let mut with_trailing = PacketHeader::new(1, 6, 1, 0, 3).encode_packet(b"abc");
        with_trailing.extend_from_slice(b"EXTRA");
        let (hdr, body) = PacketHeader::decode_packet(&with_trailing).unwrap();
        assert_eq!(hdr.length, 23);
        assert_eq!(body, b"abc");

        // 5. Invalid magic (neither src nor dst has route bit 31 set)
        let mut bad_magic = PacketHeader::new(42, 6, 1, 0, 0).encode_packet(&[]);
        bad_magic[6..10].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        assert!(matches!(
            PacketHeader::decode_packet(&bad_magic),
            Err(CodecError::InvalidMagic(0x1234_5678))
        ));

        // 6. Oversized body (> MAX_BODY_LEN) rejected instead of truncating length to u16
        let oversized = vec![0u8; MAX_BODY_LEN + 1];
        let hdr = PacketHeader::new(42, 73, 1, 0, 0);
        assert!(matches!(
            hdr.try_encode_packet(&oversized),
            Err(CodecError::PacketTooLarge { .. })
        ));

        // 7. Strict UTF-8 reader rejects invalid UTF-8 bytes
        let mut bad_utf8 = Vec::new();
        bad_utf8.extend_from_slice(&3u16.to_le_bytes());
        bad_utf8.extend_from_slice(&[0xFF, 0xFE, 0x00]);
        let mut r = Reader::new(&bad_utf8);
        assert!(matches!(r.read_string_strict(), Err(CodecError::InvalidUtf8)));
    }
}
