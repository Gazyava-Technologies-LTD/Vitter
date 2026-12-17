//! Viber SyncHistory archive (`Viber-History-*.zip`) parser and SQLite importer.
//!
//! Verified against `Viber.exe` 29.9.2 (`DatabaseImporter::startTask` `0x14057dee0`,
//! `0x141077e00`, `0x141077ed0`, `0x141078230`, `0x1410788b0`, `0x141078a00`):
//! - Archive is a standard ZIP file containing `messages*` (1-to-1) and `group_messages*` (groups).
//! - Each file is a stream of length-prefixed records: `len(u16 LE)` followed by `payload[len]`.
//! - `DBMessageReceivedMsg` (`0x14107a070` -> `0x1410788b0`) and `DBGroupMessageReceivedMsg`
//!   (`0x14107a1a0` -> `0x141078a00`) share the exact wire primitives (`u16`-length UTF-8 strings,
//!   little-endian integers).

use std::io::{Cursor, Read};

use thiserror::Error;
use zip::ZipArchive;

use crate::codec::Reader;
use crate::storage::{ChatRecord, ContactRecord, MessageRecord, Storage};

#[derive(Debug, Error)]
pub enum HistoryImportError {
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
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
    pub media_type: u8,
    pub time_sent_ms: i64,
    pub text: String,
    pub message_token: u64,
    pub flags: u32,
    pub client_name: String,
    pub download_id: String,
    pub bucket: String,
    pub peer_mid: String,
}

#[derive(Debug, Clone)]
pub struct ParsedGroupMessage {
    pub group_id: u64,
    pub media_type: u8,
    pub time_sent_ms: i64,
    pub text: String,
    pub message_token: u64,
    pub flags: u32,
    pub origin_phone: String,
    pub client_name: String,
    pub download_id: String,
    pub bucket: String,
    pub sender_mid: String,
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

/// Decodes one `DBMessageReceivedMsg` record (`0x14107a070` -> `0x1410788b0`).
pub fn decode_db_direct_message(buf: &[u8]) -> Option<ParsedDirectMessage> {
    let mut r = Reader::new(buf);
    // 0x14107a070: OriginPhoneNumber(String), MediaType(u8), TimeSent(u64), Text(String)
    let origin_phone = r.read_string().ok()?;
    let media_type = r.read_u8().ok()?;
    let time_sent = r.read_u64().ok()?;
    let text = r.read_string().ok()?;

    // 0x141079de0: MessageToken(u64), Flags(u32)
    let message_token = r.read_u64_or_default();
    let flags = r.read_u32_or_default();

    // 0x141079b20: Location (lat: i32, lon: i32)
    let _lat = r.read_i32_or_default();
    let _lon = r.read_i32_or_default();

    // 0x1410798a0: DownloadID(String)
    let download_id = r.read_string_or_default();

    // 0x141079620: Thumbnail(ArrayU16<u8>) + ClientName(String)
    let thumb_len = r.read_u16_or_default() as usize;
    let _ = r.skip(thumb_len.min(r.remaining()));
    let client_name = r.read_string_or_default();

    // 0x141079320: MsgSeq(u64) + Duration(u32)
    let _seq_u64 = r.read_u64_or_default();
    let _dur = r.read_u32_or_default();

    // 0x141078ec0: flags2(u32) + BucketName(String)
    let _extra_u32 = r.read_u32_or_default();
    let bucket = r.read_string_or_default();

    // Optional tail: MsgInfo / PeerMID
    let mut peer_mid = String::new();
    if !r.is_eof() {
        let _msg_info = r.read_string_or_default();
        if !r.is_eof() {
            let _more = r.read_u32_or_default();
            if !r.is_eof() {
                peer_mid = r.read_string_or_default();
            }
        }
    }

    if origin_phone.is_empty() && peer_mid.is_empty() {
        return None;
    }

    Some(ParsedDirectMessage {
        origin_phone,
        media_type,
        time_sent_ms: normalize_timestamp_ms(time_sent),
        text,
        message_token,
        flags,
        client_name,
        download_id,
        bucket,
        peer_mid,
    })
}

/// Decodes one `DBGroupMessageReceivedMsg` record (`0x14107a1a0` -> `0x141078a00`).
pub fn decode_db_group_message(buf: &[u8]) -> Option<ParsedGroupMessage> {
    let mut r = Reader::new(buf);
    // 0x14107a1a0: MediaType(u8), TimeSent(u64), Text(String), GroupID(u64)
    let media_type = r.read_u8().ok()?;
    let time_sent = r.read_u64().ok()?;
    let text = r.read_string().ok()?;
    let group_id = r.read_u64().ok()?;

    // 0x141079f60: OriginPhoneNumber(String), ClientName(String), MessageToken(u64)
    let origin_phone = r.read_string_or_default();
    let client_name = r.read_string_or_default();
    let message_token = r.read_u64_or_default();

    // 0x141079c60: Flags(u32), GroupName(String)
    let flags = r.read_u32_or_default();
    let _group_name = r.read_string_or_default();

    // 0x1410799d0: Location(lat: i32, lon: i32)
    let _lat = r.read_i32_or_default();
    let _lon = r.read_i32_or_default();

    // 0x141079770: DownloadID(String)
    let download_id = r.read_string_or_default();

    // 0x1410794a0: Thumbnail(ArrayU16<u8>) + BucketName(String)
    let thumb_len = r.read_u16_or_default() as usize;
    let _ = r.skip(thumb_len.min(r.remaining()));
    let bucket = r.read_string_or_default();

    // Optional tail: MsgSeq / SenderMID
    let mut sender_mid = String::new();
    if !r.is_eof() {
        let _u1 = r.read_u32_or_default();
        if !r.is_eof() {
            let _msg_info = r.read_string_or_default();
            if !r.is_eof() {
                sender_mid = r.read_string_or_default();
            }
        }
    }

    if group_id == 0 {
        return None;
    }

    Some(ParsedGroupMessage {
        group_id,
        media_type,
        time_sent_ms: normalize_timestamp_ms(time_sent),
        text,
        message_token,
        flags,
        origin_phone,
        client_name,
        download_id,
        bucket,
        sender_mid,
    })
}

/// Imports a decrypted `Viber-History-*.zip` buffer into `Storage`.
pub fn import_history_zip(
    storage: &Storage,
    zip_bytes: &[u8],
    my_phone: &str,
    my_mid: &str,
) -> Result<HistoryImportStats, HistoryImportError> {
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))?;
    let mut stats = HistoryImportStats::default();
    let mut touched_chats = std::collections::HashSet::<String>::new();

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
                    } else {
                        m.peer_mid.clone()
                    };
                    let chat_id = format!("peer:{peer}");
                    // Viber outgoing flag bits: SENT_MESSAGE (0x02) or DELIVERED (0x04) or bit 0x20000
                    let is_outgoing = (m.flags & 0x02) != 0
                        || (!my_phone.is_empty() && m.origin_phone == my_phone);
                    if !m.client_name.is_empty() {
                        let _ = storage.upsert_contact(&ContactRecord {
                            id: peer.clone(),
                            phone_number: m.origin_phone.clone(),
                            member_id: m.peer_mid.clone(),
                            name: m.client_name.clone(),
                            avatar_download_id: String::new(),
                        });
                    }
                    let display_name = storage.resolve_display_name(&peer, &m.client_name);
                    let body = if m.text.is_empty() && m.media_type > 0 {
                        format!("[Media #{}]", m.media_type)
                    } else {
                        m.text.clone()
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
                    let _ = storage.upsert_message(&MessageRecord {
                        token,
                        seq: 0,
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
                    });
                    touched_chats.insert(chat_id);
                    stats.direct_messages += 1;
                }
            } else if let Some(m) = decode_db_group_message(rec) {
                let chat_id = format!("group:{}", m.group_id);
                let is_outgoing = (m.flags & 0x02) != 0
                    || (!my_phone.is_empty() && m.origin_phone == my_phone)
                    || (!my_mid.is_empty() && m.sender_mid == my_mid);
                let sender_key = if !m.origin_phone.is_empty() {
                    m.origin_phone.clone()
                } else {
                    m.sender_mid.clone()
                };
                if !m.client_name.is_empty() && !sender_key.is_empty() {
                    let _ = storage.upsert_contact(&ContactRecord {
                        id: sender_key.clone(),
                        phone_number: m.origin_phone.clone(),
                        member_id: m.sender_mid.clone(),
                        name: m.client_name.clone(),
                        avatar_download_id: String::new(),
                    });
                }
                let sender_name = if is_outgoing {
                    "You".to_string()
                } else {
                    storage.resolve_display_name(&sender_key, &m.client_name)
                };
                let body = if m.text.is_empty() && m.media_type > 0 {
                    format!("[Media #{}]", m.media_type)
                } else {
                    m.text.clone()
                };
                let _ = storage.upsert_chat(&ChatRecord {
                    id: chat_id.clone(),
                    is_group: true,
                    group_id: m.group_id,
                    peer_number: String::new(),
                    name: format!("Group #{}", m.group_id),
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
                let _ = storage.upsert_message(&MessageRecord {
                    token,
                    seq: 0,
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
                });
                touched_chats.insert(chat_id);
                stats.group_messages += 1;
            }
        }
    }

    stats.chats_touched = touched_chats.len();
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Writer;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn import_history_zip_parses_direct_and_group_records() {
        let mut direct_rec = Writer::new();
        direct_rec.write_string("375291112233");
        direct_rec.write_u8(0);
        direct_rec.write_u64(1_700_000_000_000);
        direct_rec.write_string("Hello from phone history");
        direct_rec.write_u64(555001);
        direct_rec.write_u32(0);
        direct_rec.write_i32(0);
        direct_rec.write_i32(0);
        direct_rec.write_string("");
        direct_rec.write_u16(0);
        direct_rec.write_string("Alice");
        let direct_bytes = direct_rec.into_bytes();

        let mut grp_rec = Writer::new();
        grp_rec.write_u8(0);
        grp_rec.write_u64(1_700_000_100_000);
        grp_rec.write_string("Group history message");
        grp_rec.write_u64(987654321);
        grp_rec.write_string("375294445566");
        grp_rec.write_string("Bob");
        grp_rec.write_u64(555002);
        grp_rec.write_u32(0);
        grp_rec.write_string("Test Group");
        let grp_bytes = grp_rec.into_bytes();

        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            zw.start_file("messages_0", opts).unwrap();
            zw.write_all(&(direct_bytes.len() as u16).to_le_bytes()).unwrap();
            zw.write_all(&direct_bytes).unwrap();
            zw.start_file("group_messages_0", opts).unwrap();
            zw.write_all(&(grp_bytes.len() as u16).to_le_bytes()).unwrap();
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
        let gmsgs = storage.list_messages("group:987654321", 10, None).unwrap();
        assert_eq!(gmsgs.len(), 1);
        assert_eq!(gmsgs[0].body, "Group history message");
        let _ = std::fs::remove_file(&tmp);
    }
}
