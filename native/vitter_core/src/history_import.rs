//! Viber SyncHistory archive (`Viber-History-*.zip`) parser and SQLite importer.
//!
//! Verified 1:1 against `Viber.exe` 29.9.2 (`DatabaseImporter::startTask` `0x14057dee0`,
//! `0x141077ed0`, `0x141078230`, `0x1410788b0`..`0x14107a070`, `0x141078a00`..`0x14107a1a0`,
//! and `dbImporter::ConvertIntoAsyncType` `0x14057cfb0`, `0x14057ed80`, `0x14057f370`):
//! - Archive is a standard ZIP file containing `messages*` (1-to-1) and `group_messages*` (groups).
//! - Each file is a raw stream of length-prefixed records: `len(u16 LE)` + `payload[len]`.
//! - Both record formats carry a 20-byte `UDID`, embedded `Thumbnail` bytes, 34-byte
//!   `EncryptionParams` (`key[16] + tag[16] + flags[u16]`), and `MsgInfo` JSON.
//! - `DBGroupMessageReceivedMsg` ends with trailing `group_type: u8` (`+0x17c`), where `5` = My Notes.
//! - Outgoing flag bits in `Flags` (`+0x68` direct, `+0x90` group) are `SENT_MESSAGE (0x10)` and
//!   `DELIVERED_MESSAGE (0x20)`, i.e. `(flags & 0x30) != 0`.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::Path;

use thiserror::Error;
use zip::ZipArchive;

use crate::codec::Reader;
use crate::storage::{
    is_business_peer_id, media_preview_label, ChatRecord, MessageRecord, Storage, StorageError,
};

#[derive(Debug, Error)]
pub enum HistoryImportError {
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
}

#[derive(Debug, Clone, Default)]
pub struct HistoryImportStats {
    pub files_processed: usize,
    pub direct_messages: usize,
    pub group_messages: usize,
    pub chats_touched: usize,
    pub thumbnails_saved: usize,
}

#[derive(Debug, Clone)]
pub struct ParsedDirectMessage {
    pub origin_phone: String,
    pub message_token: u64,
    pub text: String,
    pub time_sent_ms: i64,
    pub flags: u32,
    pub seq: u32,
    pub lat: i32,
    pub lon: i32,
    pub media_type: u8,
    pub bucket: String,
    pub download_id: String,
    pub thumbnail: Vec<u8>,
    pub client_id: String,
    pub duration: u32,
    pub msg_info: String,
    pub enc_params_hex: String,
    pub peer_mid: String,
}

#[derive(Debug, Clone)]
pub struct ParsedGroupMessage {
    pub group_id: u64,
    pub group_name: String,
    pub message_token: u64,
    pub origin_phone: String,
    pub text: String,
    pub time_sent_ms: i64,
    pub flags: u32,
    pub seq: u32,
    pub sender_mid: String,
    pub lat: i32,
    pub lon: i32,
    pub media_type: u8,
    pub bucket: String,
    pub download_id: String,
    pub thumbnail: Vec<u8>,
    pub duration: u32,
    pub msg_info: String,
    pub enc_params_hex: String,
    pub group_type: u8,
}

const UNKNOWN_NUMBER_SENTINEL: &str = "unknown_number";
/// Viber `OfflineData.Flags`: `SENT_MESSAGE (0x10) | DELIVERED_MESSAGE (0x20)`.
const FLAG_OUTGOING_MASK: u32 = 0x30;
/// `DBGroupMessageReceivedMsg` `+0x17c`: `group_type == 5` identifies Viber My Notes.
const GROUP_TYPE_MY_NOTES: u8 = 5;

fn clean_identifier(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == UNKNOWN_NUMBER_SENTINEL {
        String::new()
    } else {
        trimmed.to_string()
    }
}

fn normalize_timestamp_ms(raw: u64) -> i64 {
    if raw == 0 {
        return 0;
    }
    if raw < 10_000_000_000 {
        (raw.saturating_mul(1000)) as i64
    } else {
        raw as i64
    }
}

/// Reads Viber `EncryptionParams` (`0x141079160`: `key[16] + tag[16] + optional flags[u16]`).
/// Returns 68-char lowercase hex string only if key is non-zero.
fn read_encryption_params_hex(r: &mut Reader<'_>) -> String {
    if r.remaining() < 32 {
        return String::new();
    }
    let key = r.read_fixed::<16>().unwrap_or([0u8; 16]);
    let tag = r.read_fixed::<16>().unwrap_or([0u8; 16]);
    let flags = if r.remaining() >= 2 {
        r.read_u16_or_default()
    } else {
        0
    };
    if key.iter().all(|&b| b == 0) {
        return String::new();
    }
    let mut raw = [0u8; 34];
    raw[0..16].copy_from_slice(&key);
    raw[16..32].copy_from_slice(&tag);
    raw[32..34].copy_from_slice(&flags.to_le_bytes());
    hex::encode(raw)
}

fn same_phone(a: &str, b: &str) -> bool {
    let a = a.trim().trim_start_matches('+');
    let b = b.trim().trim_start_matches('+');
    !a.is_empty() && !b.is_empty() && a == b
}

fn looks_like_image_bytes(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 {
        return None;
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some("png")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else {
        None
    }
}

fn save_thumbnail(media_dir: Option<&Path>, token: u64, thumb: &[u8]) -> String {
    let Some(dir) = media_dir else {
        return String::new();
    };
    let Some(ext) = looks_like_image_bytes(thumb) else {
        return String::new();
    };
    let path = dir.join(format!("thumb_{token}.{ext}"));
    if path.exists() || std::fs::write(&path, thumb).is_ok() {
        path.to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

fn extract_msg_info_text_and_sender(
    msg_info: &str,
    media_type: u8,
) -> (Option<String>, Option<String>) {
    if msg_info.trim().is_empty() {
        return (None, None);
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(msg_info) else {
        return (None, None);
    };
    let file_info = val.get("fileInfo").or_else(|| val.get("FileInfo"));
    let poll_obj = val
        .get("poll")
        .or_else(|| val.get("Poll"))
        .or_else(|| val.get("survey"));
    let pa_data = val
        .get("pa_message_data")
        .or_else(|| val.get("PAInfo"))
        .or_else(|| val.get("pa_info"));

    // Only extract `fileInfo.FileName` as visible body for FILE (10), never for Photo/Video/GIF/VideoNote.
    let file_name_candidate = if media_type == 10 {
        file_info
            .and_then(|f| {
                f.get("FileName")
                    .or_else(|| f.get("fileName"))
                    .or_else(|| f.get("file_name"))
            })
            .or_else(|| val.get("FileName"))
            .or_else(|| val.get("fileName"))
            .or_else(|| val.get("file_name"))
    } else {
        None
    };

    let text = file_name_candidate
        .or_else(|| {
            poll_obj.and_then(|p| {
                p.get("question")
                    .or_else(|| p.get("Question"))
                    .or_else(|| p.get("title"))
                    .or_else(|| p.get("Title"))
            })
        })
        .or_else(|| val.get("quiz_text"))
        .or_else(|| val.get("Title"))
        .or_else(|| val.get("title"))
        .or_else(|| val.get("communityName"))
        .or_else(|| val.get("Text"))
        .or_else(|| val.get("text"))
        .or_else(|| val.get("Caption"))
        .or_else(|| val.get("caption"))
        .or_else(|| val.get("Description"))
        .or_else(|| val.get("description"))
        .or_else(|| val.get("descr"))
        .or_else(|| val.get("URL"))
        .or_else(|| val.get("Url"))
        .or_else(|| val.get("url"))
        .or_else(|| val.get("ActionBody"))
        .or_else(|| val.get("inviteLink"))
        .or_else(|| val.get("generalInviteLink"))
        .or_else(|| pa_data.and_then(|p| p.get("text").or_else(|| p.get("Title"))))
        .or_else(|| val.get("Name"))
        .or_else(|| val.get("name"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            // RichMedia business cards store visible text inside Buttons[*].Text
            val.get("RichMedia")
                .or_else(|| val.get("rich_media"))
                .and_then(|rm| rm.get("Buttons"))
                .and_then(|b| b.as_array())
                .and_then(|arr| {
                    let parts: Vec<&str> = arr
                        .iter()
                        .filter_map(|btn| {
                            btn.get("Text")
                                .or_else(|| btn.get("text"))
                                .and_then(|t| t.as_str())
                        })
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .take(2)
                        .collect();
                    if parts.is_empty() {
                        None
                    } else {
                        Some(parts.join(" — "))
                    }
                })
        });
    let sender = val
        .get("pushName")
        .or_else(|| val.get("SenderName"))
        .or_else(|| val.get("senderName"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    (text, sender)
}

/// Decodes one `DBMessageReceivedMsg` record (`0x14107a070` -> `0x1410788b0`).
pub fn decode_db_direct_message(buf: &[u8]) -> Option<ParsedDirectMessage> {
    let mut r = Reader::new(buf);

    // D0 (0x14107a070): OriginPhoneNumber(String), UDID([u8; 20]), MessageToken(u64), Text(String)
    let origin_phone = clean_identifier(r.read_string().ok()?);
    if r.remaining() < 20 {
        return None;
    }
    r.skip(20); // 20-byte UDID
    let message_token = r.read_u64().ok()?;
    let text = r.read_string().ok()?;

    // D1 (0x141079de0): TimeSent(u64), Flags(u32), Seq(u32)
    let time_sent = r.read_u64_or_default();
    let flags = r.read_u32_or_default();
    let seq = r.read_u32_or_default();

    // D2 (0x141079b20): Location(lon: i32, lat: i32), MediaType(u8) — Viber wire order is longitude FIRST!
    let lon = r.read_i32_or_default();
    let lat = r.read_i32_or_default();
    let media_type = r.read_u8_or_default();

    // D3 (0x1410798a0): BucketName(String), DownloadID(String)
    let bucket = r.read_string_or_default();
    let download_id = r.read_string_or_default();

    // D4 (0x141079620): Thumbnail(u16 len + bytes), ClientName/PeerID(String)
    let thumb_len = r.read_u16_or_default() as usize;
    let take_len = thumb_len.min(r.remaining());
    let thumbnail = r.read_exact(take_len).unwrap_or(&[]).to_vec();
    let client_id = clean_identifier(r.read_string_or_default());

    // D5 (0x141079320): ServerTime(u64), Duration(u32)
    let _server_time = r.read_u64_or_default();
    let duration = r.read_u32_or_default();

    // D6 (0x141078ec0): Flags2(u32), MsgInfo(String)
    let _flags2 = r.read_u32_or_default();
    let msg_info = r.read_string_or_default();

    // D7 (0x141078c10): EncryptionParams(34B) + u16
    let enc_params_hex = read_encryption_params_hex(&mut r);
    let _tail_u16 = r.read_u16_or_default();

    // D8 (0x1410788b0): u32 + PeerMID/EncryptedPhone(String)
    let _tail_u32 = r.read_u32_or_default();
    let peer_mid = clean_identifier(r.read_string_or_default());

    if origin_phone.is_empty() && client_id.is_empty() && peer_mid.is_empty() {
        return None;
    }

    Some(ParsedDirectMessage {
        origin_phone,
        message_token,
        text,
        time_sent_ms: normalize_timestamp_ms(time_sent),
        flags,
        seq,
        lat,
        lon,
        media_type,
        bucket,
        download_id,
        thumbnail,
        client_id,
        duration,
        msg_info,
        enc_params_hex,
        peer_mid,
    })
}

/// Decodes one `DBGroupMessageReceivedMsg` record (`0x14107a1a0` -> `0x141078a00` + `+0x17c` byte).
pub fn decode_db_group_message(buf: &[u8]) -> Option<ParsedGroupMessage> {
    let mut r = Reader::new(buf);

    // G0 (0x14107a1a0): UDID([u8; 20]), GroupID(u64), GroupName(String), MessageToken(u64)
    if r.remaining() < 20 {
        return None;
    }
    r.skip(20); // 20-byte UDID
    let group_id = r.read_u64().ok()?;
    let group_name = r.read_string().ok()?;
    let message_token = r.read_u64().ok()?;

    // G1 (0x141079f60): OriginPhoneNumber(String), Text(String), TimeSent(u64), Flags(u32)
    let origin_phone = clean_identifier(r.read_string_or_default());
    let text = r.read_string_or_default();
    let time_sent = r.read_u64_or_default();
    let flags = r.read_u32_or_default();

    // G2 (0x141079c60): Seq(u32), SenderMID(String), ServerTime(u64)
    let seq = r.read_u32_or_default();
    let sender_mid = clean_identifier(r.read_string_or_default());
    let _server_time = r.read_u64_or_default();

    // G3 (0x1410799d0): Location(lon: i32, lat: i32), MediaType(u8) — Viber wire order is longitude FIRST!
    let lon = r.read_i32_or_default();
    let lat = r.read_i32_or_default();
    let media_type = r.read_u8_or_default();

    // G4 (0x141079770): BucketName(String), DownloadID(String)
    let bucket = r.read_string_or_default();
    let download_id = r.read_string_or_default();

    // G5 (0x1410794a0): Thumbnail(u16 len + bytes), Duration(u32)
    let thumb_len = r.read_u16_or_default() as usize;
    let take_len = thumb_len.min(r.remaining());
    let thumbnail = r.read_exact(take_len).unwrap_or(&[]).to_vec();
    let duration = r.read_u32_or_default();

    // G6 (0x141079010): Flags2(u32), MsgInfo(String)
    let _flags2 = r.read_u32_or_default();
    let msg_info = r.read_string_or_default();

    // G7 (0x141078d80): GroupRole(u32) + EncryptionParams(34B)
    let _group_role = r.read_u32_or_default();
    let enc_params_hex = read_encryption_params_hex(&mut r);

    // G8 (0x141078a00): u16 + u32
    let _tail_u16 = r.read_u16_or_default();
    let _tail_u32 = r.read_u32_or_default();

    // Trailing byte read by 0x14107848a -> [rbx + 0x17c] (`group_type`, 5 = My Notes)
    let group_type = if !r.is_eof() {
        r.read_u8_or_default()
    } else {
        0
    };

    if group_id == 0 {
        return None;
    }

    Some(ParsedGroupMessage {
        group_id,
        group_name,
        message_token,
        origin_phone,
        text,
        time_sent_ms: normalize_timestamp_ms(time_sent),
        flags,
        seq,
        sender_mid,
        lat,
        lon,
        media_type,
        bucket,
        download_id,
        thumbnail,
        duration,
        msg_info,
        enc_params_hex,
        group_type,
    })
}

/// Imports a decrypted `Viber-History-*.zip` buffer into `Storage` inside a single SQLite transaction,
/// saving embedded thumbnails into `media_dir` when provided.
pub fn import_history_zip(
    storage: &Storage,
    zip_bytes: &[u8],
    my_phone: &str,
    my_mid: &str,
    media_dir: Option<&Path>,
) -> Result<HistoryImportStats, HistoryImportError> {
    import_history_zip_with_progress(storage, zip_bytes, my_phone, my_mid, media_dir, |_| {})
}

/// Same as `import_history_zip`, invoking `on_progress(0..=100)` periodically as bytes are imported.
pub fn import_history_zip_with_progress<F: FnMut(u8)>(
    storage: &Storage,
    zip_bytes: &[u8],
    my_phone: &str,
    my_mid: &str,
    media_dir: Option<&Path>,
    mut on_progress: F,
) -> Result<HistoryImportStats, HistoryImportError> {
    if let Some(dir) = media_dir {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))?;
    let mut total_bytes: usize = 0;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let name = entry.name().to_ascii_lowercase();
            if name.contains("messages") {
                total_bytes = total_bytes.saturating_add(entry.size() as usize);
            }
        }
    }
    let mut processed_bytes: usize = 0;
    let mut last_pct: u8 = 0;
    let mut stats = HistoryImportStats::default();
    let mut touched_chats = HashSet::<String>::new();
    let mut name_cache = HashMap::<String, String>::new();

    if let Ok(contacts) = storage.list_contacts() {
        for c in contacts {
            if c.name.trim().is_empty() {
                continue;
            }
            if !c.id.is_empty() {
                name_cache.insert(c.id.clone(), c.name.clone());
                name_cache.insert(c.id.trim_start_matches('+').to_string(), c.name.clone());
            }
            if !c.phone_number.is_empty() {
                name_cache.insert(c.phone_number.clone(), c.name.clone());
                name_cache.insert(
                    c.phone_number.trim_start_matches('+').to_string(),
                    c.name.clone(),
                );
            }
            if !c.member_id.is_empty() {
                name_cache.insert(c.member_id.clone(), c.name.clone());
            }
        }
    }

    let resolve_cached = |cache: &mut HashMap<String, String>, id: &str, fallback: &str| -> String {
        if !fallback.trim().is_empty() {
            return fallback.trim().to_string();
        }
        if id.is_empty() {
            return String::new();
        }
        if let Some(hit) = cache.get(id) {
            return hit.clone();
        }
        let clean = id.trim_start_matches('+');
        if let Some(hit) = cache.get(clean) {
            return hit.clone();
        }
        let resolved = storage.resolve_display_name(id, "");
        cache.insert(id.to_string(), resolved.clone());
        resolved
    };

    storage.begin_transaction()?;
    let import_res: Result<(), HistoryImportError> = (|| {
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name().to_ascii_lowercase();
            let is_group_file = name.contains("group_messages") || name.contains("groupmessages");
            let is_direct_file = !is_group_file && name.contains("messages");
            if !is_group_file && !is_direct_file {
                continue;
            }
            let mut raw = Vec::new();
            entry.read_to_end(&mut raw)?;
            stats.files_processed += 1;

            let mut pos = 0usize;
            while pos + 2 <= raw.len() {
                let rec_len = u16::from_le_bytes([raw[pos], raw[pos + 1]]) as usize;
                pos += 2;
                if rec_len == 0 || pos + rec_len > raw.len() {
                    break;
                }
                let rec = &raw[pos..pos + rec_len];
                pos += rec_len;
                processed_bytes = processed_bytes.saturating_add(rec_len + 2);
                if total_bytes > 0 {
                    let pct = ((processed_bytes.saturating_mul(100)) / total_bytes).min(100) as u8;
                    if pct >= last_pct.saturating_add(3) {
                        last_pct = pct;
                        on_progress(pct);
                    }
                }

                if is_direct_file {
                    if let Some(m) = decode_db_direct_message(rec) {
                        let peer = if !m.origin_phone.is_empty() {
                            m.origin_phone.clone()
                        } else if !m.client_id.is_empty() {
                            m.client_id.clone()
                        } else {
                            m.peer_mid.clone()
                        };
                        if peer.is_empty() {
                            continue;
                        }
                        let chat_id = format!("peer:{peer}");
                        let is_outgoing = (m.flags & FLAG_OUTGOING_MASK) != 0;
                        let (info_text, info_sender) =
                            extract_msg_info_text_and_sender(&m.msg_info, m.media_type);
                        let display_name = resolve_cached(
                            &mut name_cache,
                            &peer,
                            if !is_outgoing {
                                info_sender.as_deref().unwrap_or("")
                            } else {
                                ""
                            },
                        );
                        let body = if !m.text.is_empty() {
                            m.text.clone()
                        } else if let Some(t) = info_text {
                            t
                        } else {
                            String::new()
                        };
                        let chat_preview = if !body.is_empty() {
                            body.clone()
                        } else if m.media_type > 0 {
                            media_preview_label(m.media_type).to_string()
                        } else {
                            String::new()
                        };
                        let sender_name = if is_outgoing {
                            "You".to_string()
                        } else {
                            display_name.clone()
                        };
                        let chat_type = if is_business_peer_id(&peer) { 3 } else { 0 };
                        let token = if m.message_token > 0 {
                            m.message_token
                        } else {
                            (m.time_sent_ms.max(1) as u64) * 1000 + (stats.direct_messages as u64)
                        };
                        let thumb_path = save_thumbnail(media_dir, token, &m.thumbnail);
                        if !thumb_path.is_empty() {
                            stats.thumbnails_saved += 1;
                        }
                        let _ = storage.upsert_chat(&ChatRecord {
                            id: chat_id.clone(),
                            is_group: false,
                            group_id: 0,
                            peer_number: peer.clone(),
                            name: display_name,
                            avatar_download_id: String::new(),
                            avatar_local_path: String::new(),
                            last_message_text: chat_preview,
                            last_message_sender: sender_name.clone(),
                            last_message_time: m.time_sent_ms,
                            unread_count: 0,
                            is_muted: false,
                            is_pinned: false,
                            member_count: 2,
                            chat_type,
                            ..Default::default()
                        });
                        let _ = storage.upsert_message_with_options(
                            &MessageRecord {
                                token,
                                seq: m.seq,
                                chat_id: chat_id.clone(),
                                sender_id: if is_outgoing {
                                    my_phone.to_string()
                                } else {
                                    peer
                                },
                                sender_name,
                                body,
                                media_type: m.media_type,
                                download_id: m.download_id,
                                bucket: m.bucket,
                                local_path: String::new(),
                                timestamp: m.time_sent_ms,
                                is_outgoing,
                                status: 2,
                                thumb_path,
                                enc_params_hex: m.enc_params_hex,
                                msg_info: m.msg_info,
                                lat: m.lat,
                                lon: m.lon,
                                duration: m.duration,
                                ..Default::default()
                            },
                            false,
                        );
                        touched_chats.insert(chat_id);
                        stats.direct_messages += 1;
                    }
                } else if let Some(m) = decode_db_group_message(rec) {
                    let chat_id = format!("group:{}", m.group_id);
                    let is_my_notes = m.group_type == GROUP_TYPE_MY_NOTES
                        || m.msg_info.contains("\"checkedToken\"");
                    let is_outgoing = is_my_notes
                        || (m.flags & FLAG_OUTGOING_MASK) != 0
                        || same_phone(&m.origin_phone, my_phone)
                        || (!my_mid.is_empty() && m.sender_mid == my_mid);
                    let sender_key = if !m.origin_phone.is_empty() {
                        m.origin_phone.clone()
                    } else {
                        m.sender_mid.clone()
                    };
                    let (info_text, info_sender) =
                        extract_msg_info_text_and_sender(&m.msg_info, m.media_type);
                    let sender_name = if is_outgoing {
                        "You".to_string()
                    } else {
                        resolve_cached(
                            &mut name_cache,
                            &sender_key,
                            info_sender.as_deref().unwrap_or(""),
                        )
                    };
                    let body = if !m.text.is_empty() {
                        m.text.clone()
                    } else if let Some(t) = info_text {
                        t
                    } else {
                        String::new()
                    };
                    let chat_preview = if !body.is_empty() {
                        body.clone()
                    } else if m.media_type > 0 {
                        media_preview_label(m.media_type).to_string()
                    } else {
                        String::new()
                    };
                    let (group_title, chat_type, is_pinned) = if is_my_notes {
                        ("My Notes".to_string(), 4u8, true)
                    } else {
                        let title = if !m.group_name.trim().is_empty() {
                            m.group_name.trim().to_string()
                        } else {
                            format!("Group #{}", m.group_id)
                        };
                        let ct = if m.group_type == 2 || m.group_type == 3 {
                            2u8
                        } else {
                            1u8
                        };
                        (title, ct, false)
                    };
                    let token = if m.message_token > 0 {
                        m.message_token
                    } else {
                        (m.time_sent_ms.max(1) as u64) * 1000 + (stats.group_messages as u64)
                    };
                    let thumb_path = save_thumbnail(media_dir, token, &m.thumbnail);
                    if !thumb_path.is_empty() {
                        stats.thumbnails_saved += 1;
                    }
                    let _ = storage.upsert_chat(&ChatRecord {
                        id: chat_id.clone(),
                        is_group: !is_my_notes,
                        group_id: m.group_id,
                        peer_number: String::new(),
                        name: group_title,
                        avatar_download_id: String::new(),
                        avatar_local_path: String::new(),
                        last_message_text: chat_preview,
                        last_message_sender: sender_name.clone(),
                        last_message_time: m.time_sent_ms,
                        unread_count: 0,
                        is_muted: false,
                        is_pinned,
                        member_count: 0,
                        chat_type,
                        ..Default::default()
                    });
                    let note_checked = m.msg_info.contains("\"checked\":true")
                        || m.msg_info.contains("\"isChecked\":true");
                    let _ = storage.upsert_message_with_options(
                        &MessageRecord {
                            token,
                            seq: m.seq,
                            chat_id: chat_id.clone(),
                            sender_id: sender_key,
                            sender_name,
                            body,
                            media_type: m.media_type,
                            download_id: m.download_id,
                            bucket: m.bucket,
                            local_path: String::new(),
                            timestamp: m.time_sent_ms,
                            is_outgoing,
                            status: 2,
                            thumb_path,
                            enc_params_hex: m.enc_params_hex,
                            msg_info: m.msg_info,
                            lat: m.lat,
                            lon: m.lon,
                            duration: m.duration,
                            note_checked,
                            ..Default::default()
                        },
                        false,
                    );
                    touched_chats.insert(chat_id);
                    stats.group_messages += 1;
                }
            }
        }
        Ok(())
    })();

    match import_res {
        Ok(()) => {
            let _ = storage.set_meta("history_meta_v2", "1");
            storage.commit_transaction()?;
            stats.chats_touched = touched_chats.len();
            Ok(stats)
        }
        Err(e) => {
            let _ = storage.rollback_transaction();
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Writer;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn import_history_zip_parses_direct_group_notes_thumbnails_and_enc_params() {
        let fake_jpeg = [0xFFu8, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0];
        let enc_key = [0xAAu8; 16];
        let enc_tag = [0xBBu8; 16];

        // Direct photo message with embedded thumbnail + EncryptionParams
        let mut direct_rec = Writer::new();
        direct_rec.write_string("375291112233");
        direct_rec.write_raw(&[0x11u8; 20]);
        direct_rec.write_u64(555001);
        direct_rec.write_string("Hello from phone history");
        direct_rec.write_u64(1_700_000_000_000);
        direct_rec.write_u32(0x30); // outgoing
        direct_rec.write_u32(7);
        direct_rec.write_i32(0);
        direct_rec.write_i32(0);
        direct_rec.write_u8(1); // Photo
        direct_rec.write_string("media-share");
        direct_rec.write_string("0-02-05-directphoto");
        direct_rec.write_u16(fake_jpeg.len() as u16);
        direct_rec.write_raw(&fake_jpeg);
        direct_rec.write_string("unknown_number");
        direct_rec.write_u64(1_700_000_000_000);
        direct_rec.write_u32(0);
        direct_rec.write_u32(0);
        direct_rec.write_string("");
        direct_rec.write_raw(&enc_key);
        direct_rec.write_raw(&enc_tag);
        direct_rec.write_u16(1);
        let direct_bytes = direct_rec.into_bytes();

        // My Notes group record (group_type = 5 at trailing byte +0x17c)
        let mut notes_rec = Writer::new();
        notes_rec.write_raw(&[0x22u8; 20]);
        notes_rec.write_u64(987654321);
        notes_rec.write_string("");
        notes_rec.write_u64(555002);
        notes_rec.write_string("375299999999");
        notes_rec.write_string("Buy milk");
        notes_rec.write_u64(1_700_000_100_000);
        notes_rec.write_u32(0x30);
        notes_rec.write_u32(9);
        notes_rec.write_string("");
        notes_rec.write_u64(1_700_000_100_000);
        notes_rec.write_i32(0);
        notes_rec.write_i32(0);
        notes_rec.write_u8(0);
        notes_rec.write_string("");
        notes_rec.write_string("");
        notes_rec.write_u16(0);
        notes_rec.write_u32(0);
        notes_rec.write_u32(0);
        notes_rec.write_string("");
        notes_rec.write_u32(0);
        notes_rec.write_raw(&[0u8; 34]); // empty enc params
        notes_rec.write_u16(0);
        notes_rec.write_u32(0);
        notes_rec.write_u8(5); // GROUP_TYPE_MY_NOTES
        let notes_bytes = notes_rec.into_bytes();

        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zw.start_file("messages_0", opts).unwrap();
            zw.write_all(&(direct_bytes.len() as u16).to_le_bytes())
                .unwrap();
            zw.write_all(&direct_bytes).unwrap();
            zw.start_file("group_messages_0", opts).unwrap();
            zw.write_all(&(notes_bytes.len() as u16).to_le_bytes())
                .unwrap();
            zw.write_all(&notes_bytes).unwrap();
            zw.finish().unwrap();
        }

        let tmp_dir = std::env::temp_dir().join("vitter_test_history_media");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let tmp = std::env::temp_dir().join("vitter_test_history_import.db");
        let _ = std::fs::remove_file(&tmp);
        let storage = Storage::open(&tmp).unwrap();
        let stats = import_history_zip(
            &storage,
            buf.get_ref(),
            "375299999999",
            "",
            Some(&tmp_dir),
        )
        .unwrap();
        assert_eq!(stats.direct_messages, 1);
        assert_eq!(stats.group_messages, 1);
        assert_eq!(stats.thumbnails_saved, 1);

        let msgs = storage.list_messages("peer:375291112233", 10, None).unwrap();
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].is_outgoing);
        assert!(!msgs[0].thumb_path.is_empty());
        assert_eq!(msgs[0].enc_params_hex.len(), 68);

        let chats = storage.list_chats().unwrap();
        let notes_chat = chats.iter().find(|c| c.id == "group:987654321").unwrap();
        assert_eq!(notes_chat.name, "My Notes");
        assert_eq!(notes_chat.chat_type, 4);
        assert!(notes_chat.is_pinned);

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
