//! Viber SyncHistory archive (`Viber-History-*.zip`) parser and SQLite importer.
//!
//! Verified 1:1 against `Viber.exe` 29.9.2 (`DatabaseImporter::startTask` `0x14057dee0`,
//! `0x141077ed0`, `0x141078230`, `0x1410788b0`..`0x14107a070`, `0x141078a00`..`0x14107a1a0`,
//! and `dbImporter::ConvertIntoAsyncType` `0x14057cfb0`, `0x14057ed80`, `0x14057f370`):
//! - Archive is a standard ZIP file containing `messages*` (1-to-1) and `group_messages*` (groups).
//! - Each file is a raw stream of length-prefixed records: `len(u16 LE)` + `payload[len]`.
//! - Both record formats begin with a 20-byte `UDID` (`DBMessageReceivedMsg` after `OriginPhoneNumber`,
//!   `DBGroupMessageReceivedMsg` at offset 0).
//! - Outgoing flag bits in `Flags` (`+0x68` direct, `+0x90` group) are `SENT_MESSAGE (0x10)` and
//!   `DELIVERED_MESSAGE (0x20)`, i.e. `(flags & 0x30) != 0`.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

use thiserror::Error;
use zip::ZipArchive;

use crate::codec::Reader;
use crate::storage::{
    media_preview_label, ChatRecord, MessageRecord, Storage, StorageError,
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
}

#[derive(Debug, Clone)]
pub struct ParsedDirectMessage {
    pub origin_phone: String,
    pub message_token: u64,
    pub text: String,
    pub time_sent_ms: i64,
    pub flags: u32,
    pub seq: u32,
    pub media_type: u8,
    pub bucket: String,
    pub download_id: String,
    pub client_id: String,
    pub msg_info: String,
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
    pub media_type: u8,
    pub bucket: String,
    pub download_id: String,
    pub msg_info: String,
}

const UNKNOWN_NUMBER_SENTINEL: &str = "unknown_number";
/// Viber `OfflineData.Flags`: `SENT_MESSAGE (0x10) | DELIVERED_MESSAGE (0x20)`.
const FLAG_OUTGOING_MASK: u32 = 0x30;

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

fn skip_encryption_params(r: &mut Reader<'_>) {
    // 0x141079160: 16-byte key + 16-byte iv/mac + optional u16 flags
    if r.remaining() >= 32 {
        let _ = r.skip(32);
        if r.remaining() >= 2 {
            let _ = r.read_u16_or_default();
        }
    }
}

fn same_phone(a: &str, b: &str) -> bool {
    let a = a.trim().trim_start_matches('+');
    let b = b.trim().trim_start_matches('+');
    !a.is_empty() && !b.is_empty() && a == b
}

fn extract_msg_info_text_and_sender(msg_info: &str) -> (Option<String>, Option<String>) {
    if msg_info.trim().is_empty() {
        return (None, None);
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(msg_info) else {
        return (None, None);
    };
    let text = val
        .get("Title")
        .or_else(|| val.get("FileName"))
        .or_else(|| val.get("Text"))
        .or_else(|| val.get("Name"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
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

    // D2 (0x141079b20): Location(lat: i32, lon: i32), MediaType(u8)
    let _lat = r.read_i32_or_default();
    let _lon = r.read_i32_or_default();
    let media_type = r.read_u8_or_default();

    // D3 (0x1410798a0): BucketName(String), DownloadID(String)
    let bucket = r.read_string_or_default();
    let download_id = r.read_string_or_default();

    // D4 (0x141079620): Thumbnail(u16 len + bytes), ClientName/PeerID(String)
    let thumb_len = r.read_u16_or_default() as usize;
    let _ = r.skip(thumb_len.min(r.remaining()));
    let client_id = clean_identifier(r.read_string_or_default());

    // D5 (0x141079320): ServerTime(u64), Duration(u32)
    let _server_time = r.read_u64_or_default();
    let _duration = r.read_u32_or_default();

    // D6 (0x141078ec0): Flags2(u32), MsgInfo(String)
    let _flags2 = r.read_u32_or_default();
    let msg_info = r.read_string_or_default();

    // D7 (0x141078c10): EncryptionParams(34B) + u16
    skip_encryption_params(&mut r);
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
        media_type,
        bucket,
        download_id,
        client_id,
        msg_info,
        peer_mid,
    })
}

/// Decodes one `DBGroupMessageReceivedMsg` record (`0x14107a1a0` -> `0x141078a00`).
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

    // G3 (0x1410799d0): Location(lat: i32, lon: i32), MediaType(u8)
    let _lat = r.read_i32_or_default();
    let _lon = r.read_i32_or_default();
    let media_type = r.read_u8_or_default();

    // G4 (0x141079770): BucketName(String), DownloadID(String)
    let bucket = r.read_string_or_default();
    let download_id = r.read_string_or_default();

    // G5 (0x1410794a0): Thumbnail(u16 len + bytes), Duration(u32)
    let thumb_len = r.read_u16_or_default() as usize;
    let _ = r.skip(thumb_len.min(r.remaining()));
    let _duration = r.read_u32_or_default();

    // G6 (0x141079010): Flags2(u32), MsgInfo(String)
    let _flags2 = r.read_u32_or_default();
    let msg_info = r.read_string_or_default();

    // G7 (0x141078d80): GroupRole(u32) + EncryptionParams(34B)
    let _group_role = r.read_u32_or_default();
    skip_encryption_params(&mut r);

    // G8 (0x141078a00): u16 + u32
    let _tail_u16 = r.read_u16_or_default();
    let _tail_u32 = r.read_u32_or_default();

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
        media_type,
        bucket,
        download_id,
        msg_info,
    })
}

/// Imports a decrypted `Viber-History-*.zip` buffer into `Storage` inside a single SQLite transaction.
pub fn import_history_zip(
    storage: &Storage,
    zip_bytes: &[u8],
    my_phone: &str,
    my_mid: &str,
) -> Result<HistoryImportStats, HistoryImportError> {
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))?;
    let mut stats = HistoryImportStats::default();
    let mut touched_chats = HashSet::<String>::new();
    let mut name_cache = HashMap::<String, String>::new();

    // Pre-seed name cache from existing contacts so 15k records resolve in O(1) without extra SQL.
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
                        let (info_text, info_sender) = extract_msg_info_text_and_sender(&m.msg_info);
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
                        let _ = storage.upsert_chat(&ChatRecord {
                            id: chat_id.clone(),
                            is_group: false,
                            group_id: 0,
                            peer_number: peer.clone(),
                            name: display_name,
                            avatar_download_id: String::new(),
                            avatar_local_path: String::new(),
                            last_message_text: body.clone(),
                            last_message_sender: sender_name.clone(),
                            last_message_time: m.time_sent_ms,
                            unread_count: 0,
                            is_muted: false,
                            is_pinned: false,
                            member_count: 2,
                        });
                        let token = if m.message_token > 0 {
                            m.message_token
                        } else {
                            (m.time_sent_ms.max(1) as u64) * 1000 + (stats.direct_messages as u64)
                        };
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
                            },
                            false,
                        );
                        touched_chats.insert(chat_id);
                        stats.direct_messages += 1;
                    }
                } else if let Some(m) = decode_db_group_message(rec) {
                    let chat_id = format!("group:{}", m.group_id);
                    let is_outgoing = (m.flags & FLAG_OUTGOING_MASK) != 0
                        || same_phone(&m.origin_phone, my_phone)
                        || (!my_mid.is_empty() && m.sender_mid == my_mid);
                    let sender_key = if !m.origin_phone.is_empty() {
                        m.origin_phone.clone()
                    } else {
                        m.sender_mid.clone()
                    };
                    let (info_text, info_sender) = extract_msg_info_text_and_sender(&m.msg_info);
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
                    } else if m.media_type > 0 {
                        media_preview_label(m.media_type).to_string()
                    } else {
                        String::new()
                    };
                    let group_title = if !m.group_name.trim().is_empty() {
                        m.group_name.trim().to_string()
                    } else {
                        format!("Group #{}", m.group_id)
                    };
                    let _ = storage.upsert_chat(&ChatRecord {
                        id: chat_id.clone(),
                        is_group: true,
                        group_id: m.group_id,
                        peer_number: String::new(),
                        name: group_title,
                        avatar_download_id: String::new(),
                        avatar_local_path: String::new(),
                        last_message_text: body.clone(),
                        last_message_sender: sender_name.clone(),
                        last_message_time: m.time_sent_ms,
                        unread_count: 0,
                        is_muted: false,
                        is_pinned: false,
                        member_count: 0,
                    });
                    let token = if m.message_token > 0 {
                        m.message_token
                    } else {
                        (m.time_sent_ms.max(1) as u64) * 1000 + (stats.group_messages as u64)
                    };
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
    fn import_history_zip_parses_direct_and_group_records() {
        // Exact DBMessageReceivedMsg wire layout (0x14107a070 -> 0x1410788b0)
        let mut direct_rec = Writer::new();
        direct_rec.write_string("375291112233"); // OriginPhoneNumber
        direct_rec.write_raw(&[0x11u8; 20]); // 20-byte UDID
        direct_rec.write_u64(555001); // MessageToken
        direct_rec.write_string("Hello from phone history"); // Text
        direct_rec.write_u64(1_700_000_000_000); // TimeSent
        direct_rec.write_u32(0x30); // Flags: SENT_MESSAGE | DELIVERED_MESSAGE (outgoing)
        direct_rec.write_u32(7); // Seq
        direct_rec.write_i32(0); // lat
        direct_rec.write_i32(0); // lon
        direct_rec.write_u8(0); // MediaType
        direct_rec.write_string("bucket1"); // BucketName
        direct_rec.write_string("dl-direct-1"); // DownloadID
        direct_rec.write_u16(0); // Thumbnail len
        direct_rec.write_string("unknown_number"); // ClientName/PeerID
        direct_rec.write_u64(1_700_000_000_000); // ServerTime
        direct_rec.write_u32(0); // Duration
        direct_rec.write_u32(0); // Flags2
        direct_rec.write_string(""); // MsgInfo
        let direct_bytes = direct_rec.into_bytes();

        // Exact DBGroupMessageReceivedMsg wire layout (0x14107a1a0 -> 0x141078a00)
        let mut grp_rec = Writer::new();
        grp_rec.write_raw(&[0x22u8; 20]); // 20-byte UDID
        grp_rec.write_u64(987654321); // GroupID
        grp_rec.write_string("Test Group"); // GroupName
        grp_rec.write_u64(555002); // MessageToken
        grp_rec.write_string("375294445566"); // OriginPhoneNumber
        grp_rec.write_string("Group history message"); // Text
        grp_rec.write_u64(1_700_000_100_000); // TimeSent
        grp_rec.write_u32(0); // Flags (incoming)
        grp_rec.write_u32(9); // Seq
        grp_rec.write_string("sender-mid-bob"); // SenderMID
        grp_rec.write_u64(1_700_000_100_000); // ServerTime
        grp_rec.write_i32(0); // lat
        grp_rec.write_i32(0); // lon
        grp_rec.write_u8(1); // MediaType (photo)
        grp_rec.write_string("bucket2"); // BucketName
        grp_rec.write_string("dl-grp-1"); // DownloadID
        grp_rec.write_u16(0); // Thumbnail len
        grp_rec.write_u32(0); // Duration
        grp_rec.write_u32(0); // Flags2
        grp_rec.write_string(r#"{"pushName":"Bob"}"#); // MsgInfo
        let grp_bytes = grp_rec.into_bytes();

        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zw.start_file("messages_0", opts).unwrap();
            zw.write_all(&(direct_bytes.len() as u16).to_le_bytes())
                .unwrap();
            zw.write_all(&direct_bytes).unwrap();
            zw.start_file("group_messages_0", opts).unwrap();
            zw.write_all(&(grp_bytes.len() as u16).to_le_bytes())
                .unwrap();
            zw.write_all(&grp_bytes).unwrap();
            zw.finish().unwrap();
        }

        let tmp = std::env::temp_dir().join("vitter_test_history_import.db");
        let _ = std::fs::remove_file(&tmp);
        let storage = Storage::open(&tmp).unwrap();
        let stats = import_history_zip(&storage, buf.get_ref(), "375299999999", "").unwrap();
        assert_eq!(stats.direct_messages, 1);
        assert_eq!(stats.group_messages, 1);
        assert_eq!(stats.chats_touched, 2);

        let msgs = storage.list_messages("peer:375291112233", 10, None).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].body, "Hello from phone history");
        assert_eq!(msgs[0].timestamp, 1_700_000_000_000);
        assert!(msgs[0].is_outgoing);
        assert_eq!(msgs[0].download_id, "dl-direct-1");

        let gmsgs = storage.list_messages("group:987654321", 10, None).unwrap();
        assert_eq!(gmsgs.len(), 1);
        assert_eq!(gmsgs[0].body, "Group history message");
        assert_eq!(gmsgs[0].timestamp, 1_700_000_100_000);
        assert!(!gmsgs[0].is_outgoing);
        assert_eq!(gmsgs[0].sender_name, "Bob");
        assert_eq!(gmsgs[0].media_type, 1);
        assert_eq!(gmsgs[0].download_id, "dl-grp-1");

        let chats = storage.list_chats().unwrap();
        let grp_chat = chats.iter().find(|c| c.id == "group:987654321").unwrap();
        assert_eq!(grp_chat.name, "Test Group");
        assert_eq!(grp_chat.unread_count, 0);

        let _ = std::fs::remove_file(&tmp);
    }
}
