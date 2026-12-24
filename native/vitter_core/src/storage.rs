//! Cross-platform local SQLite storage (`vitter.db`) for account credentials,
//! contacts, chats, group participants, and message history.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::keystore::{self, KeystoreError};

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("keystore error: {0}")]
    Keystore(#[from] KeystoreError),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountState {
    pub udid_hex: String,
    pub device_key_hex: String,
    pub phone_number: String,
    pub member_id: String,
    pub encrypted_member_id: String,
    pub display_name: String,
    pub activated: bool,
    #[serde(default)]
    pub avatar_download_id: String,
    #[serde(default)]
    pub avatar_local_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContactRecord {
    pub id: String,
    pub phone_number: String,
    pub member_id: String,
    pub name: String,
    pub avatar_download_id: String,
    #[serde(default)]
    pub avatar_local_path: String,
    #[serde(default)]
    pub is_blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChatRecord {
    pub id: String,
    pub is_group: bool,
    pub group_id: u64,
    pub peer_number: String,
    pub name: String,
    pub avatar_download_id: String,
    pub avatar_local_path: String,
    pub last_message_text: String,
    pub last_message_sender: String,
    pub last_message_time: i64,
    pub unread_count: i64,
    pub is_muted: bool,
    pub is_pinned: bool,
    pub member_count: i64,
    /// 0 = direct, 1 = group, 2 = community/channel, 3 = business/public account, 4 = my notes
    #[serde(default)]
    pub chat_type: u8,
    #[serde(default)]
    pub pinned_message_token: u64,
    #[serde(default)]
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParticipantRecord {
    pub chat_id: String,
    pub member_id: String,
    pub phone_number: String,
    pub name: String,
    pub role: u32,
    pub avatar_download_id: String,
    #[serde(default)]
    pub avatar_local_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MessageRecord {
    pub token: u64,
    pub seq: u32,
    pub chat_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub body: String,
    pub media_type: u8,
    pub download_id: String,
    pub bucket: String,
    pub local_path: String,
    pub timestamp: i64,
    pub is_outgoing: bool,
    pub status: i8, // -1=failed, 0=sending, 1=sent, 2=delivered, 3=read
    #[serde(default)]
    pub thumb_path: String,
    #[serde(default)]
    pub enc_params_hex: String,
    #[serde(default)]
    pub msg_info: String,
    #[serde(default)]
    pub lat: i32,
    #[serde(default)]
    pub lon: i32,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub is_edited: bool,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub reactions: String,
    #[serde(default)]
    pub note_checked: bool,
    #[serde(default)]
    pub is_deleted_remotely: bool,
    #[serde(default)]
    pub edit_history: String,
}

pub struct Storage {
    conn: Connection,
    data_dir: PathBuf,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        let data_dir = db_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&data_dir)?;
        let conn = Connection::open(db_path)?;
        keystore::restrict_file_permissions(db_path);
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS account (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                udid_hex TEXT NOT NULL DEFAULT '',
                device_key_hex TEXT NOT NULL DEFAULT '',
                phone_number TEXT NOT NULL DEFAULT '',
                member_id TEXT NOT NULL DEFAULT '',
                encrypted_member_id TEXT NOT NULL DEFAULT '',
                display_name TEXT NOT NULL DEFAULT '',
                activated INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS contacts (
                id TEXT PRIMARY KEY,
                phone_number TEXT NOT NULL DEFAULT '',
                member_id TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL DEFAULT '',
                avatar_download_id TEXT NOT NULL DEFAULT ''
            );
            CREATE INDEX IF NOT EXISTS idx_contacts_phone ON contacts(phone_number);
            CREATE INDEX IF NOT EXISTS idx_contacts_mid ON contacts(member_id);

            CREATE TABLE IF NOT EXISTS chats (
                id TEXT PRIMARY KEY,
                is_group INTEGER NOT NULL DEFAULT 0,
                group_id INTEGER NOT NULL DEFAULT 0,
                peer_number TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL DEFAULT '',
                avatar_download_id TEXT NOT NULL DEFAULT '',
                avatar_local_path TEXT NOT NULL DEFAULT '',
                last_message_text TEXT NOT NULL DEFAULT '',
                last_message_sender TEXT NOT NULL DEFAULT '',
                last_message_time INTEGER NOT NULL DEFAULT 0,
                unread_count INTEGER NOT NULL DEFAULT 0,
                is_muted INTEGER NOT NULL DEFAULT 0,
                is_pinned INTEGER NOT NULL DEFAULT 0,
                member_count INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS participants (
                chat_id TEXT NOT NULL,
                member_id TEXT NOT NULL,
                phone_number TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL DEFAULT '',
                role INTEGER NOT NULL DEFAULT 0,
                avatar_download_id TEXT NOT NULL DEFAULT '',
                PRIMARY KEY (chat_id, member_id)
            );

            CREATE TABLE IF NOT EXISTS messages (
                token INTEGER PRIMARY KEY,
                seq INTEGER NOT NULL DEFAULT 0,
                chat_id TEXT NOT NULL,
                sender_id TEXT NOT NULL DEFAULT '',
                sender_name TEXT NOT NULL DEFAULT '',
                body TEXT NOT NULL DEFAULT '',
                media_type INTEGER NOT NULL DEFAULT 0,
                download_id TEXT NOT NULL DEFAULT '',
                bucket TEXT NOT NULL DEFAULT '',
                local_path TEXT NOT NULL DEFAULT '',
                timestamp INTEGER NOT NULL DEFAULT 0,
                is_outgoing INTEGER NOT NULL DEFAULT 0,
                status INTEGER NOT NULL DEFAULT 1
            );
            CREATE INDEX IF NOT EXISTS idx_messages_chat_time ON messages(chat_id, timestamp DESC, token DESC);

            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL DEFAULT ''
            );
            "#,
        )?;
        // Non-destructive migrations for existing vitter.db files
        let _ = conn.execute(
            "ALTER TABLE chats ADD COLUMN chat_type INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN thumb_path TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN enc_params_hex TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN msg_info TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN lat INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN lon INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN duration INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE contacts ADD COLUMN avatar_local_path TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE contacts ADD COLUMN is_blocked INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE chats ADD COLUMN pinned_message_token INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE chats ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN is_edited INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN reactions TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN note_checked INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN is_deleted_remotely INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE messages ADD COLUMN edit_history TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE account ADD COLUMN avatar_download_id TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE account ADD COLUMN avatar_local_path TEXT NOT NULL DEFAULT ''",
            [],
        );
        let storage = Self { conn, data_dir };
        let _ = storage.backfill_chat_types();
        let _ = storage.run_one_time_data_fixes();
        let _ = storage.repair_contacts_and_chat_names();
        // Any outgoing message still in status=0 from a previous process never got OP 74 confirmation.
        let _ = storage.conn.execute(
            "UPDATE messages SET status = -1 WHERE status = 0 AND is_outgoing = 1",
            [],
        );
        // Normalize any microsecond timestamps (e.g. ms * 1000) back to Unix milliseconds.
        let _ = storage.conn.execute(
            "UPDATE messages SET timestamp = timestamp / 1000 WHERE timestamp >= 10000000000000",
            [],
        );
        let _ = storage.conn.execute(
            "UPDATE chats SET last_message_time = last_message_time / 1000 WHERE last_message_time >= 10000000000000",
            [],
        );
        storage.migrate_encrypt_history_v1()?;
        let _ = storage.fix_formatted_previews_v1();
        Ok(storage)
    }

    fn seal_field(&self, plain: &str) -> Result<String, StorageError> {
        if plain.is_empty() || plain.starts_with(keystore::STRING_PREFIX) {
            return Ok(plain.to_string());
        }
        Ok(keystore::seal_string(&self.data_dir, plain)?)
    }

    fn unseal_field(&self, stored: &str) -> Result<String, StorageError> {
        if stored.is_empty() {
            return Ok(String::new());
        }
        if stored.starts_with(keystore::STRING_PREFIX) {
            return Ok(keystore::unseal_string(&self.data_dir, stored)?);
        }
        Ok(stored.to_string())
    }

    fn unseal_message(&self, mut m: MessageRecord) -> Result<MessageRecord, StorageError> {
        m.body = self.unseal_field(&m.body)?;
        m.msg_info = self.unseal_field(&m.msg_info)?;
        m.enc_params_hex = self.unseal_field(&m.enc_params_hex)?;
        m.reactions = self.unseal_field(&m.reactions)?;
        m.edit_history = self.unseal_field(&m.edit_history)?;
        Ok(m)
    }

    fn is_synthetic_placeholder_body(s: &str) -> bool {
        matches!(
            s,
            "[Photo]"
                | "[Video]"
                | "[Voice message]"
                | "[File]"
                | "[Sticker]"
                | "[Location]"
                | "[GIF]"
                | "[Formatted message]"
                | "[URL]"
                | "[Contact]"
                | "[Secret media]"
                | "[Business message]"
                | "[Viber Pay]"
                | "[Video note]"
                | "[Attachment]"
                | "[Media]"
        )
    }

    /// One-time atomic migration that encrypts all legacy plaintext message/chat/account
    /// history columns in `vitter.db` with the per-profile OS-backed master key (`keystore.rs`)
    /// and runs `VACUUM` to scrub old plaintext SQLite pages from disk.
    fn migrate_encrypt_history_v1(&self) -> Result<(), StorageError> {
        if self.get_meta("history_encryption_v1").as_deref() == Some("1") {
            return Ok(());
        }
        let mut migrated = 0usize;
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let res = (|| -> Result<(), StorageError> {
            // 1. Encrypt sensitive message columns
            let msg_rows: Vec<(i64, String, String, String, String, String)> = {
                let mut stmt = self.conn.prepare(
                    "SELECT token, body, msg_info, enc_params_hex, reactions, edit_history FROM messages",
                )?;
                let mapped = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })?;
                let mut rows = Vec::new();
                for row in mapped {
                    rows.push(row?);
                }
                rows
            };
            for (token, body, msg_info, enc_params, reactions, edit_hist) in msg_rows {
                let needs = [&body, &msg_info, &enc_params, &reactions, &edit_hist]
                    .iter()
                    .any(|s| !s.is_empty() && !s.starts_with(keystore::STRING_PREFIX));
                if needs {
                    self.conn.execute(
                        "UPDATE messages SET body = ?2, msg_info = ?3, enc_params_hex = ?4, reactions = ?5, edit_history = ?6 WHERE token = ?1",
                        params![
                            token,
                            self.seal_field(&body)?,
                            self.seal_field(&msg_info)?,
                            self.seal_field(&enc_params)?,
                            self.seal_field(&reactions)?,
                            self.seal_field(&edit_hist)?,
                        ],
                    )?;
                    migrated += 1;
                }
            }

            // 2. Encrypt chat last-message previews
            let chat_rows: Vec<(String, String)> = {
                let mut stmt = self.conn.prepare("SELECT id, last_message_text FROM chats")?;
                let mapped = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                let mut rows = Vec::new();
                for row in mapped {
                    rows.push(row?);
                }
                rows
            };
            for (chat_id, last_text) in chat_rows {
                if !last_text.is_empty() && !last_text.starts_with(keystore::STRING_PREFIX) {
                    self.conn.execute(
                        "UPDATE chats SET last_message_text = ?2 WHERE id = ?1",
                        params![chat_id, self.seal_field(&last_text)?],
                    )?;
                    migrated += 1;
                }
            }

            // 3. Encrypt sensitive account columns
            let acct_row: Option<(String, String, String, String)> = self
                .conn
                .query_row(
                    "SELECT udid_hex, device_key_hex, phone_number, display_name FROM account WHERE id = 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            if let Some((udid, dev_key, phone, disp)) = acct_row {
                let needs = [&udid, &dev_key, &phone, &disp]
                    .iter()
                    .any(|s| !s.is_empty() && !s.starts_with(keystore::STRING_PREFIX));
                if needs {
                    self.conn.execute(
                        "UPDATE account SET udid_hex = ?1, device_key_hex = ?2, phone_number = ?3, display_name = ?4 WHERE id = 1",
                        params![
                            self.seal_field(&udid)?,
                            self.seal_field(&dev_key)?,
                            self.seal_field(&phone)?,
                            self.seal_field(&disp)?,
                        ],
                    )?;
                    migrated += 1;
                }
            }

            self.set_meta("history_encryption_v1", "1")?;
            Ok(())
        })();
        match res {
            Ok(()) => {
                self.conn.execute_batch("COMMIT")?;
                if migrated > 0 {
                    // Scrub freed plaintext pages from the SQLite file after one-time migration.
                    let _ = self.conn.execute_batch("VACUUM;");
                }
                Ok(())
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    fn run_one_time_data_fixes(&self) -> Result<(), StorageError> {
        // 1. Viber wire Location is (longitude, latitude); swap any previously imported (lon, lat) rows once.
        if self.get_meta("location_lonlat_fix_v1").as_deref() != Some("1") {
            let _ = self.conn.execute(
                "UPDATE messages SET lat = lon, lon = lat WHERE lat != 0 OR lon != 0",
                [],
            );
            let _ = self.set_meta("location_lonlat_fix_v1", "1");
        }
        // 2. Clear auto-extracted internal filenames from photo/video body (keep real user captions).
        if self.get_meta("clean_media_filename_body_v1").as_deref() != Some("1") {
            let _ = self.conn.execute(
                r#"
                UPDATE messages
                SET body = ''
                WHERE media_type IN (1, 3, 6, 11, 14)
                  AND body != ''
                  AND msg_info != ''
                  AND (
                      body = COALESCE(json_extract(msg_info, '$.fileInfo.FileName'), '')
                      OR body = COALESCE(json_extract(msg_info, '$.FileInfo.FileName'), '')
                      OR body = COALESCE(json_extract(msg_info, '$.file_name'), '')
                  )
                "#,
                [],
            );
            let _ = self.set_meta("clean_media_filename_body_v1", "1");
        }
        // 3. Messages in My Notes (chat_type = 4) are always outgoing (sent by self on phone or desktop).
        if self.get_meta("notes_outgoing_fix_v1").as_deref() != Some("1") {
            let _ = self.conn.execute(
                r#"
                UPDATE messages
                SET is_outgoing = 1,
                    sender_name = 'You'
                WHERE is_outgoing = 0
                  AND chat_id IN (SELECT id FROM chats WHERE chat_type = 4)
                "#,
                [],
            );
            let _ = self.conn.execute(
                "UPDATE chats SET unread_count = 0 WHERE chat_type = 4",
                [],
            );
            let _ = self.set_meta("notes_outgoing_fix_v1", "1");
        }
        // 4. Unpin My Notes once so newer active chats naturally appear above it (matching Rakuten Viber).
        if self.get_meta("unpin_my_notes_v1").as_deref() != Some("1") {
            let _ = self.conn.execute(
                "UPDATE chats SET is_pinned = 0 WHERE chat_type = 4",
                [],
            );
            let _ = self.set_meta("unpin_my_notes_v1", "1");
        }
        // 5. Detach personal contacts that were accidentally merged with `External:*` business IDs
        // by the old empty-`phone_digits` SQL match, and clear stolen personal names/0-03 avatars on
        // `peer:External:*` business chats so real brand names and logos are re-fetched cleanly.
        if self.get_meta("fix_corrupted_business_contacts_v1").as_deref() != Some("1") {
            let mut corrupted_contacts: Vec<(String, String, String)> = Vec::new();
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT id, phone_number, member_id FROM contacts WHERE phone_number LIKE 'External:%' OR phone_number LIKE 'pa:%' OR phone_number LIKE 'bm:%'",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        if is_viber_mid(&row.0) {
                            corrupted_contacts.push(row);
                        }
                    }
                }
            }
            for (cid, _biz_peer, cur_mid) in corrupted_contacts {
                let restored_mid = if is_viber_mid(&cur_mid) {
                    cur_mid
                } else {
                    cid.clone()
                };
                let _ = self.conn.execute(
                    "UPDATE contacts SET phone_number = '', member_id = ?2 WHERE id = ?1",
                    params![cid, restored_mid],
                );
            }
            // Reset business chats (`External:*`) that inherited a personal user's name/0-03 avatar
            let _ = self.conn.execute(
                r#"
                UPDATE chats
                SET name = peer_number,
                    avatar_download_id = '',
                    avatar_local_path = ''
                WHERE (id LIKE 'peer:External:%' OR peer_number LIKE 'External:%')
                  AND (
                      avatar_download_id LIKE '0-03-%'
                      OR avatar_local_path LIKE '%0-03-%'
                  )
                "#,
                [],
            );
            let _ = self.set_meta("fix_corrupted_business_contacts_v1", "1");
        }
        // 6. Clean any garbled business chat names caused by the old 1-byte OP 399 `app_type` offset
        // (names containing NUL bytes or JSON fragments like `"biz_desc"`).
        if self.get_meta("fix_garbled_external_names_v1").as_deref() != Some("1") {
            let _ = self.conn.execute(
                r#"
                UPDATE chats
                SET name = peer_number
                WHERE (id LIKE 'peer:External:%' OR peer_number LIKE 'External:%')
                  AND (instr(name, char(0)) > 0 OR name LIKE '%biz_desc%' OR length(name) > 120)
                "#,
                [],
            );
            let _ = self.set_meta("fix_garbled_external_names_v1", "1");
        }
        Ok(())
    }

    /// Recomputes clean previews for chats whose last message is a formatted message (`media_type = 7`)
    /// or raw JSON template (`[{"Type":...`).
    fn fix_formatted_previews_v1(&self) -> Result<(), StorageError> {
        if self.get_meta("fix_formatted_previews_v1").as_deref() == Some("1") {
            return Ok(());
        }
        let chat_ids: Vec<String> = {
            let mut stmt = self.conn.prepare(
                "SELECT DISTINCT chat_id FROM messages WHERE media_type = 7",
            )?;
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .filter_map(Result::ok)
                .collect();
            rows
        };
        for cid in chat_ids {
            let _ = self.refresh_chat_last_message(&cid);
        }
        let _ = self.set_meta("fix_formatted_previews_v1", "1");
        Ok(())
    }

    /// Lists `peer:External:<app_id>` business chats that still need a human brand name or local logo.
    pub fn list_unresolved_external_chats(&self) -> Vec<(String, u32, bool, bool)> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT id, peer_number, name, avatar_local_path FROM chats WHERE peer_number LIKE 'External:%' OR id LIKE 'peer:External:%'",
        ) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        }) {
            for (cid, peer, name, av_path) in rows.flatten() {
                let raw_id = peer
                    .strip_prefix("External:")
                    .or_else(|| cid.strip_prefix("peer:External:"))
                    .unwrap_or("");
                let Ok(app_id) = raw_id.trim().parse::<u32>() else {
                    continue;
                };
                let needs_name = is_low_quality_name(&name);
                let needs_icon = av_path.trim().is_empty()
                    || !std::path::Path::new(av_path.trim()).exists();
                if needs_name || needs_icon {
                    out.push((cid, app_id, needs_name, needs_icon));
                }
            }
        }
        out
    }

    /// Applies resolved business brand name and/or local icon path to `peer:External:<app_id>`.
    pub fn apply_business_app_metadata(
        &self,
        app_id: u32,
        brand_name: &str,
        icon_local_path: &str,
    ) -> Result<bool, StorageError> {
        let peer = format!("External:{app_id}");
        let cid = format!("peer:{peer}");
        let raw_clean_name = brand_name.trim();
        let clean_name = if raw_clean_name.contains('\0')
            || raw_clean_name.contains("biz_desc")
            || raw_clean_name.chars().count() > 120
        {
            ""
        } else {
            raw_clean_name
        };
        let clean_icon = icon_local_path.trim();
        if clean_name.is_empty() && clean_icon.is_empty() {
            return Ok(false);
        }
        let existing: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT name, avatar_local_path FROM chats WHERE id = ?1 OR peer_number = ?2 LIMIT 1",
                params![cid, peer],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((cur_name, cur_icon)) = existing else {
            return Ok(false);
        };
        let next_name = if !clean_name.is_empty() && is_low_quality_name(&cur_name) {
            clean_name.to_string()
        } else {
            cur_name.clone()
        };
        let next_icon = if !clean_icon.is_empty()
            && (cur_icon.trim().is_empty() || !std::path::Path::new(cur_icon.trim()).exists())
        {
            clean_icon.to_string()
        } else {
            cur_icon.clone()
        };
        if next_name == cur_name && next_icon == cur_icon {
            return Ok(false);
        }
        self.conn.execute(
            "UPDATE chats SET name = ?2, avatar_local_path = ?3, chat_type = 3 WHERE id = ?1 OR peer_number = ?4",
            params![cid, next_name, next_icon, peer],
        )?;
        if !clean_name.is_empty() {
            let _ = self.conn.execute(
                "UPDATE messages SET sender_name = ?2 WHERE chat_id = ?1 AND is_outgoing = 0 AND (sender_name = '' OR sender_name LIKE 'External:%')",
                params![cid, next_name],
            );
            let _ = self.conn.execute(
                "UPDATE chats SET last_message_sender = ?2 WHERE id = ?1 AND (last_message_sender = '' OR last_message_sender LIKE 'External:%')",
                params![cid, next_name],
            );
        }
        Ok(true)
    }

    pub fn get_chat_type(&self, chat_id: &str) -> Option<u8> {
        self.conn
            .query_row(
                "SELECT chat_type FROM chats WHERE id = ?1",
                params![chat_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .ok()
            .flatten()
            .map(|v| v as u8)
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![key],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_meta_u64(&self, key: &str) -> u64 {
        self.get_meta(key)
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(0)
    }

    pub fn set_meta_u64(&self, key: &str, value: u64) -> Result<(), StorageError> {
        self.set_meta(key, &value.to_string())
    }

    pub fn get_meta_bool(&self, key: &str, default: bool) -> bool {
        match self.get_meta(key).as_deref() {
            Some("1") | Some("true") => true,
            Some("0") | Some("false") => false,
            _ => default,
        }
    }

    pub fn set_meta_bool(&self, key: &str, value: bool) -> Result<(), StorageError> {
        self.set_meta(key, if value { "1" } else { "0" })
    }

    /// True if the DB has imported non-text messages (URL/Location/File) from before
    /// `msg_info`/`lat`/`lon`/`duration` were persisted, so one Sync will backfill them.
    pub fn needs_metadata_resync(&self) -> bool {
        if self.get_meta("history_meta_v2").as_deref() == Some("1") {
            return false;
        }
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM messages WHERE media_type IN (5, 8, 10) AND msg_info = '' AND lat = 0 AND lon = 0 LIMIT 1)",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            != 0
    }

    /// Classifies existing chats whose `chat_type` is still 0 (groups, communities, business accounts).
    pub fn backfill_chat_types(&self) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE chats SET chat_type = 2 WHERE chat_type = 0 AND name LIKE 'Community #%'",
            [],
        )?;
        self.conn.execute(
            "UPDATE chats SET chat_type = 1 WHERE chat_type = 0 AND is_group = 1",
            [],
        )?;
        // Alphanumeric non-phone, non-base64 direct peer IDs (e.g. brand/service senders) -> business (3)
        let mut stmt = self.conn.prepare(
            "SELECT id, peer_number FROM chats WHERE is_group = 0 AND chat_type = 0 AND peer_number != ''",
        )?;
        let rows: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(Result::ok)
            .collect();
        for (id, peer) in rows {
            if is_business_peer_id(&peer) {
                let _ = self.conn.execute(
                    "UPDATE chats SET chat_type = 3 WHERE id = ?1",
                    params![id],
                );
            }
        }
        Ok(())
    }

    pub fn load_account(&self) -> Result<Option<AccountState>, StorageError> {
        let row = self
            .conn
            .query_row(
                "SELECT udid_hex, device_key_hex, phone_number, member_id, encrypted_member_id, display_name, activated, avatar_download_id, avatar_local_path FROM account WHERE id = 1",
                [],
                |r| {
                    Ok(AccountState {
                        udid_hex: r.get(0)?,
                        device_key_hex: r.get(1)?,
                        phone_number: r.get(2)?,
                        member_id: r.get(3)?,
                        encrypted_member_id: r.get(4)?,
                        display_name: r.get(5)?,
                        activated: r.get::<_, i64>(6)? != 0,
                        avatar_download_id: r.get::<_, String>(7).unwrap_or_default(),
                        avatar_local_path: r.get::<_, String>(8).unwrap_or_default(),
                    })
                },
            )
            .optional()?;
        let Some(mut acc) = row else {
            return Ok(None);
        };
        let mut needs_migrate = false;
        for field in [
            &mut acc.udid_hex,
            &mut acc.device_key_hex,
            &mut acc.phone_number,
            &mut acc.display_name,
        ] {
            if !field.is_empty() {
                if field.starts_with(keystore::STRING_PREFIX) {
                    *field = keystore::unseal_string(&self.data_dir, field)?;
                } else {
                    needs_migrate = true;
                }
            }
        }
        if needs_migrate {
            if let (Ok(u), Ok(k), Ok(p), Ok(d)) = (
                self.seal_field(&acc.udid_hex),
                self.seal_field(&acc.device_key_hex),
                self.seal_field(&acc.phone_number),
                self.seal_field(&acc.display_name),
            ) {
                let _ = self.conn.execute(
                    "UPDATE account SET udid_hex = ?1, device_key_hex = ?2, phone_number = ?3, display_name = ?4 WHERE id = 1",
                    params![u, k, p, d],
                );
            }
        }
        Ok(Some(acc))
    }

    pub fn save_account(&self, acc: &AccountState) -> Result<(), StorageError> {
        let stored_udid = self.seal_field(&acc.udid_hex)?;
        let stored_key = self.seal_field(&acc.device_key_hex)?;
        let stored_phone = self.seal_field(&acc.phone_number)?;
        let stored_name = self.seal_field(&acc.display_name)?;
        self.conn.execute(
            r#"
            INSERT INTO account (id, udid_hex, device_key_hex, phone_number, member_id, encrypted_member_id, display_name, activated, avatar_download_id, avatar_local_path)
            VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                udid_hex = excluded.udid_hex,
                device_key_hex = excluded.device_key_hex,
                phone_number = excluded.phone_number,
                member_id = excluded.member_id,
                encrypted_member_id = excluded.encrypted_member_id,
                display_name = excluded.display_name,
                activated = excluded.activated,
                avatar_download_id = CASE WHEN excluded.avatar_download_id != '' THEN excluded.avatar_download_id ELSE account.avatar_download_id END,
                avatar_local_path = CASE WHEN excluded.avatar_local_path != '' THEN excluded.avatar_local_path ELSE account.avatar_local_path END
            "#,
            params![
                stored_udid,
                stored_key,
                stored_phone,
                acc.member_id,
                acc.encrypted_member_id,
                stored_name,
                if acc.activated { 1 } else { 0 },
                acc.avatar_download_id,
                acc.avatar_local_path,
            ],
        )?;
        Ok(())
    }

    /// Looks up the current user's own profile `(name, avatar_download_id, avatar_local_path)`
    /// from the `contacts` table by phone number or member ID.
    pub fn lookup_self_profile(&self, phone: &str, mid: &str) -> Option<(String, String, String)> {
        let p = phone.trim();
        let m = mid.trim();
        if p.is_empty() && m.is_empty() {
            return None;
        }
        let clean = normalize_phone_digits(p);
        self.conn
            .query_row(
                r#"
                SELECT name, avatar_download_id, avatar_local_path
                FROM contacts
                WHERE (?1 != '' AND (phone_number = ?1 OR id = ?1 OR LTRIM(phone_number, '+') = ?2 OR LTRIM(id, '+') = ?2))
                   OR (?3 != '' AND (member_id = ?3 OR id = ?3))
                ORDER BY
                    CASE WHEN avatar_local_path != '' THEN 0 WHEN avatar_download_id != '' THEN 1 ELSE 2 END,
                    CASE WHEN name != '' THEN 0 ELSE 1 END
                LIMIT 1
                "#,
                params![p, clean, m],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2).unwrap_or_default(),
                    ))
                },
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn clear_account(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "DELETE FROM account; DELETE FROM messages; DELETE FROM participants; DELETE FROM chats; DELETE FROM contacts;",
        )?;
        Ok(())
    }

    /// Non-authoritative contact upsert (incoming messages, group member lists, `OP 413`, `OP 265`).
    /// Never overwrites an existing human-readable saved contact name with a phone number, EMID, or
    /// public profile alias, and merges into any existing row matching by `member_id` or normalized phone.
    pub fn upsert_contact(&self, c: &ContactRecord) -> Result<(), StorageError> {
        self.upsert_contact_with_priority(c, false)
    }

    /// Authoritative phonebook contact upsert (`OP 410` AddressBookForSecondaryV2, `OP 423`
    /// AddressBookDeltaUpdateV2, history import, manual rename). Overwrites names whenever the
    /// incoming phonebook name is high-quality (not a phone number or MID).
    pub fn upsert_phonebook_contact(&self, c: &ContactRecord) -> Result<(), StorageError> {
        self.upsert_contact_with_priority(c, true)
    }

    pub fn upsert_contact_with_priority(
        &self,
        c: &ContactRecord,
        authoritative_phonebook: bool,
    ) -> Result<(), StorageError> {
        let raw_id = c.id.trim();
        let raw_phone = c.phone_number.trim();
        let raw_mid = c.member_id.trim();

        let phone = if !raw_phone.is_empty() && !is_viber_mid(raw_phone) {
            raw_phone
        } else if !raw_id.is_empty() && !is_viber_mid(raw_id) && is_phone_like(raw_id) {
            raw_id
        } else {
            ""
        };
        let mid = if !raw_mid.is_empty() {
            raw_mid
        } else if is_viber_mid(raw_phone) {
            raw_phone
        } else if is_viber_mid(raw_id) {
            raw_id
        } else {
            ""
        };
        let incoming_name = c.name.trim();
        let incoming_avatar = c.avatar_download_id.trim();
        let phone_digits = normalize_phone_digits(phone);
        let fallback_key = if !phone.is_empty() {
            phone
        } else if !mid.is_empty() {
            mid
        } else {
            raw_id
        };
        if fallback_key.is_empty() {
            return Ok(());
        }

        let incoming_is_business = is_business_peer_id(phone) || is_business_peer_id(raw_id);
        // Look up any existing contact row by id, member_id, or normalized phone number so we
        // merge into the canonical row instead of creating cross-duplicate rows.
        // Guard `LTRIM(...) = ?3` with `?3 != ''` so non-phone IDs like `External:13433`
        // (whose `phone_digits` is empty) NEVER match unrelated contacts with empty phone_number!
        let existing: Option<(String, String, String, String, String)> = self
            .conn
            .query_row(
                r#"
                SELECT id, phone_number, member_id, name, avatar_download_id
                FROM contacts
                WHERE id = ?1
                   OR (?2 != '' AND (phone_number = ?2 OR id = ?2))
                   OR (?3 != '' AND (LTRIM(phone_number, '+') = ?3 OR LTRIM(id, '+') = ?3))
                   OR (?4 != '' AND (member_id = ?4 OR id = ?4))
                ORDER BY
                    CASE WHEN name != '' THEN 0 ELSE 1 END,
                    CASE WHEN phone_number != '' AND phone_number NOT LIKE '%=' THEN 0 ELSE 1 END
                LIMIT 1
                "#,
                params![fallback_key, phone, phone_digits, mid],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?
            .filter(|(ex_id, ex_phone, _, _, _)| {
                let ex_is_business = is_business_peer_id(ex_id) || is_business_peer_id(ex_phone);
                incoming_is_business == ex_is_business
            });

        if let Some((ex_id, ex_phone, ex_mid, ex_name, ex_avatar)) = existing {
            let merged_phone = if !phone.is_empty() {
                phone.to_string()
            } else if !is_viber_mid(&ex_phone) {
                ex_phone
            } else {
                String::new()
            };
            let merged_mid = if !mid.is_empty() {
                mid.to_string()
            } else {
                ex_mid
            };
            let merged_avatar = if !incoming_avatar.is_empty() {
                incoming_avatar.to_string()
            } else {
                ex_avatar
            };
            let merged_name = choose_contact_name(&ex_name, incoming_name, authoritative_phonebook);
            self.conn.execute(
                r#"
                UPDATE contacts
                SET phone_number = ?2,
                    member_id = ?3,
                    name = ?4,
                    avatar_download_id = ?5
                WHERE id = ?1
                "#,
                params![ex_id, merged_phone, merged_mid, merged_name, merged_avatar],
            )?;
        } else {
            let stored_name = if is_viber_mid(incoming_name) {
                ""
            } else {
                incoming_name
            };
            self.conn.execute(
                r#"
                INSERT INTO contacts (id, phone_number, member_id, name, avatar_download_id)
                VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT(id) DO UPDATE SET
                    phone_number = CASE WHEN excluded.phone_number != '' THEN excluded.phone_number ELSE contacts.phone_number END,
                    member_id = CASE WHEN excluded.member_id != '' THEN excluded.member_id ELSE contacts.member_id END,
                    name = CASE WHEN excluded.name != '' AND contacts.name = '' THEN excluded.name ELSE contacts.name END,
                    avatar_download_id = CASE WHEN excluded.avatar_download_id != '' THEN excluded.avatar_download_id ELSE contacts.avatar_download_id END
                "#,
                params![fallback_key, phone, mid, stored_name, incoming_avatar],
            )?;
        }
        Ok(())
    }

    pub fn delete_contact_by_phone_or_mid(&self, phone_or_mid: &str) -> Result<(), StorageError> {
        let key = phone_or_mid.trim();
        if key.is_empty() {
            return Ok(());
        }
        let clean = normalize_phone_digits(key);
        self.conn.execute(
            "DELETE FROM contacts WHERE id = ?1 OR phone_number = ?1 OR member_id = ?1 OR (?2 != '' AND (LTRIM(phone_number, '+') = ?2 OR LTRIM(id, '+') = ?2))",
            params![key, clean],
        )?;
        Ok(())
    }

    /// Updates avatar (and repairs a low-quality name) ONLY on already-existing 1:1 chats for `key`.
    /// Never creates phantom `peer:` chats.
    pub fn update_existing_peer_chat_metadata(
        &self,
        peer_or_mid: &str,
        fallback_name: &str,
        avatar_download_id: &str,
    ) -> Result<(), StorageError> {
        let k = peer_or_mid.trim();
        if k.is_empty() {
            return Ok(());
        }
        let clean = normalize_phone_digits(k);
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, peer_number, name, avatar_download_id
            FROM chats
            WHERE is_group = 0 AND chat_type != 4
              AND (
                  id = 'peer:' || ?1
                  OR peer_number = ?1
                  OR (?2 != '' AND (LTRIM(peer_number, '+') = ?2 OR id = 'peer:+' || ?2 OR id = 'peer:' || ?2))
              )
            "#,
        )?;
        let rows: Vec<(String, String, String, String)> = stmt
            .query_map(params![k, clean], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .filter_map(Result::ok)
            .collect();
        for (cid, peer, cur_name, cur_av) in rows {
            let next_name = if !is_low_quality_name(&cur_name) {
                cur_name
            } else {
                let resolved = self.resolve_display_name(&peer, fallback_name);
                if !is_low_quality_name(&resolved) {
                    resolved
                } else {
                    cur_name
                }
            };
            let next_av = if !avatar_download_id.trim().is_empty() {
                avatar_download_id.trim().to_string()
            } else {
                cur_av
            };
            let _ = self.conn.execute(
                "UPDATE chats SET name = ?2, avatar_download_id = ?3 WHERE id = ?1",
                params![cid, next_name, next_av],
            );
        }
        Ok(())
    }

    pub fn begin_transaction(&self) -> Result<(), StorageError> {
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        Ok(())
    }

    pub fn commit_transaction(&self) -> Result<(), StorageError> {
        self.conn.execute_batch("COMMIT")?;
        Ok(())
    }

    pub fn rollback_transaction(&self) -> Result<(), StorageError> {
        let _ = self.conn.execute_batch("ROLLBACK");
        Ok(())
    }

    /// Resolves a human-readable display name, ALWAYS prioritizing saved phonebook names in `contacts`
    /// (then `participants`) over low-quality wire fallbacks such as phone numbers or MIDs/EMIDs.
    pub fn resolve_display_name(&self, identifier: &str, fallback_name: &str) -> String {
        let id = identifier.trim();
        let fb = fallback_name.trim();
        let mut weak_contact_name: Option<String> = None;

        if !id.is_empty() {
            let clean = id.trim_start_matches('+');
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT name FROM contacts WHERE (id = ?1 OR phone_number = ?1 OR member_id = ?1 OR LTRIM(phone_number, '+') = ?2 OR LTRIM(id, '+') = ?2) AND name != ''",
            ) {
                if let Ok(rows) = stmt.query_map(params![id, clean], |r| r.get::<_, String>(0)) {
                    for name in rows.filter_map(Result::ok) {
                        let t = name.trim();
                        if !is_low_quality_name(t) {
                            return t.to_string();
                        }
                        if weak_contact_name.is_none() && !t.is_empty() {
                            weak_contact_name = Some(t.to_string());
                        }
                    }
                }
            }
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT name FROM participants WHERE (member_id = ?1 OR phone_number = ?1 OR LTRIM(phone_number, '+') = ?2) AND name != ''",
            ) {
                if let Ok(rows) = stmt.query_map(params![id, clean], |r| r.get::<_, String>(0)) {
                    for name in rows.filter_map(Result::ok) {
                        let t = name.trim();
                        if !is_low_quality_name(t) {
                            return t.to_string();
                        }
                    }
                }
            }
        }

        if !is_low_quality_name(fb) {
            return fb.to_string();
        }
        if let Some(weak) = weak_contact_name {
            return weak;
        }
        if !fb.is_empty() && !fb.eq_ignore_ascii_case("unknown") {
            return fb.to_string();
        }
        id.to_string()
    }

    pub fn upsert_chat(&self, chat: &ChatRecord) -> Result<(), StorageError> {
        let effective_chat_type = if chat.chat_type > 0 {
            chat.chat_type
        } else if chat.is_group {
            1
        } else if is_business_peer_id(&chat.peer_number) {
            3
        } else {
            0
        };
        let resolved_name = if effective_chat_type == 4 {
            "My Notes".to_string()
        } else if !chat.is_group && !chat.peer_number.trim().is_empty() {
            self.resolve_display_name(&chat.peer_number, &chat.name)
        } else {
            chat.name.trim().to_string()
        };
        let existing_name: Option<String> = self
            .conn
            .query_row(
                "SELECT name FROM chats WHERE id = ?1",
                params![chat.id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let final_name = if let Some(ref ex) = existing_name {
            if effective_chat_type == 4 {
                "My Notes".to_string()
            } else if !is_low_quality_name(ex) && is_low_quality_name(&resolved_name) {
                // Never overwrite a real saved name with a phone number, EMID, or generic placeholder
                ex.clone()
            } else if !chat.is_group && !is_low_quality_name(ex) && resolved_name.is_empty() {
                ex.clone()
            } else if resolved_name.is_empty() || resolved_name == "You" {
                ex.clone()
            } else {
                resolved_name
            }
        } else {
            resolved_name
        };

        let sealed_last_msg = self.seal_field(&chat.last_message_text)?;
        self.conn.execute(
            r#"
            INSERT INTO chats (
                id, is_group, group_id, peer_number, name, avatar_download_id, avatar_local_path,
                last_message_text, last_message_sender, last_message_time, unread_count, is_muted, is_pinned, member_count, chat_type
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
            ON CONFLICT(id) DO UPDATE SET
                name = CASE WHEN excluded.name != '' THEN excluded.name ELSE chats.name END,
                avatar_download_id = CASE WHEN excluded.avatar_download_id != '' THEN excluded.avatar_download_id ELSE chats.avatar_download_id END,
                avatar_local_path = CASE WHEN excluded.avatar_local_path != '' THEN excluded.avatar_local_path ELSE chats.avatar_local_path END,
                last_message_text = CASE WHEN excluded.last_message_time >= chats.last_message_time AND excluded.last_message_text != '' THEN excluded.last_message_text ELSE chats.last_message_text END,
                last_message_sender = CASE WHEN excluded.last_message_time >= chats.last_message_time AND excluded.last_message_sender != '' THEN excluded.last_message_sender ELSE chats.last_message_sender END,
                last_message_time = MAX(chats.last_message_time, excluded.last_message_time),
                is_pinned = MAX(chats.is_pinned, excluded.is_pinned),
                member_count = CASE WHEN excluded.member_count > 0 THEN excluded.member_count ELSE chats.member_count END,
                chat_type = CASE
                    WHEN excluded.chat_type = 4 THEN 4
                    WHEN chats.chat_type = 4 THEN 4
                    WHEN excluded.chat_type IN (2, 3) THEN excluded.chat_type
                    WHEN chats.chat_type > 0 THEN chats.chat_type
                    ELSE excluded.chat_type
                END
            "#,
            params![
                chat.id,
                if chat.is_group { 1 } else { 0 },
                chat.group_id as i64,
                chat.peer_number,
                final_name,
                chat.avatar_download_id,
                chat.avatar_local_path,
                sealed_last_msg,
                chat.last_message_sender,
                chat.last_message_time,
                chat.unread_count,
                if chat.is_muted { 1 } else { 0 },
                if chat.is_pinned { 1 } else { 0 },
                chat.member_count,
                effective_chat_type as i64,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_participant(&self, p: &ParticipantRecord) -> Result<(), StorageError> {
        let key = if !p.member_id.is_empty() {
            p.member_id.clone()
        } else {
            p.phone_number.clone()
        };
        if key.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            r#"
            INSERT INTO participants (chat_id, member_id, phone_number, name, role, avatar_download_id)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(chat_id, member_id) DO UPDATE SET
                phone_number = CASE WHEN excluded.phone_number != '' THEN excluded.phone_number ELSE participants.phone_number END,
                name = CASE WHEN excluded.name != '' THEN excluded.name ELSE participants.name END,
                role = CASE WHEN excluded.role != 0 THEN excluded.role ELSE participants.role END,
                avatar_download_id = CASE WHEN excluded.avatar_download_id != '' THEN excluded.avatar_download_id ELSE participants.avatar_download_id END
            "#,
            params![
                p.chat_id,
                key,
                p.phone_number,
                p.name,
                p.role as i64,
                p.avatar_download_id
            ],
        )?;
        Ok(())
    }

    pub fn upsert_message(&self, m: &MessageRecord) -> Result<bool, StorageError> {
        self.upsert_message_with_options(m, true)
    }

    /// Upserts a message and returns `Ok(true)` if the message token was newly inserted,
    /// or `Ok(false)` if a row with the same `token` already existed (deduplicating redeliveries).
    pub fn upsert_message_with_options(
        &self,
        m: &MessageRecord,
        increment_unread: bool,
    ) -> Result<bool, StorageError> {
        let existing_body_opt: Option<String> = if m.token != 0 {
            self.conn
                .query_row(
                    "SELECT body FROM messages WHERE token = ?1 LIMIT 1",
                    params![m.token as i64],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
                .map(|raw| self.unseal_field(&raw))
                .transpose()?
        } else {
            None
        };
        let already_exists = existing_body_opt.is_some();
        let was_inserted = !already_exists;
        // If an incoming edit arrives via message redelivery with a different body, preserve edit history.
        if let Some(ref old_body) = existing_body_opt {
            if !old_body.is_empty()
                && !m.body.is_empty()
                && old_body != &m.body
                && self.get_meta_bool("morphe_keep_edit_history", true)
            {
                let _ = self.append_edit_history_entry(m.token, old_body);
            }
        }
        let resolved_sender = if m.is_outgoing {
            "You".to_string()
        } else {
            self.resolve_display_name(&m.sender_id, &m.sender_name)
        };
        let resolved_sender_is_good = !is_low_quality_name(&resolved_sender);
        let clear_placeholder_body = existing_body_opt
            .as_deref()
            .map(Self::is_synthetic_placeholder_body)
            .unwrap_or(false)
            && m.body.is_empty();
        let sealed_body = self.seal_field(&m.body)?;
        let sealed_enc_params = self.seal_field(&m.enc_params_hex)?;
        let sealed_msg_info = self.seal_field(&m.msg_info)?;
        self.conn.execute(
            r#"
            INSERT INTO messages (
                token, seq, chat_id, sender_id, sender_name, body, media_type,
                download_id, bucket, local_path, timestamp, is_outgoing, status,
                thumb_path, enc_params_hex, msg_info, lat, lon, duration
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
            ON CONFLICT(token) DO UPDATE SET
                body = CASE
                    WHEN excluded.body != '' THEN excluded.body
                    WHEN ?21 != 0 THEN ''
                    ELSE messages.body
                END,
                sender_name = CASE
                    WHEN ?20 != 0 THEN excluded.sender_name
                    WHEN messages.sender_name = '' THEN excluded.sender_name
                    ELSE messages.sender_name
                END,
                media_type = CASE WHEN excluded.media_type != 0 THEN excluded.media_type ELSE messages.media_type END,
                download_id = CASE WHEN excluded.download_id != '' THEN excluded.download_id ELSE messages.download_id END,
                bucket = CASE WHEN excluded.bucket != '' THEN excluded.bucket ELSE messages.bucket END,
                local_path = CASE WHEN excluded.local_path != '' THEN excluded.local_path ELSE messages.local_path END,
                thumb_path = CASE WHEN excluded.thumb_path != '' THEN excluded.thumb_path ELSE messages.thumb_path END,
                enc_params_hex = CASE WHEN excluded.enc_params_hex != '' THEN excluded.enc_params_hex ELSE messages.enc_params_hex END,
                msg_info = CASE WHEN excluded.msg_info != '' THEN excluded.msg_info ELSE messages.msg_info END,
                lat = CASE WHEN excluded.lat != 0 THEN excluded.lat ELSE messages.lat END,
                lon = CASE WHEN excluded.lon != 0 THEN excluded.lon ELSE messages.lon END,
                duration = CASE WHEN excluded.duration != 0 THEN excluded.duration ELSE messages.duration END,
                timestamp = CASE WHEN excluded.timestamp > 0 THEN excluded.timestamp ELSE messages.timestamp END,
                is_outgoing = excluded.is_outgoing,
                status = MAX(messages.status, excluded.status)
            "#,
            params![
                m.token as i64,
                m.seq as i64,
                m.chat_id,
                m.sender_id,
                resolved_sender,
                sealed_body,
                m.media_type as i64,
                m.download_id,
                m.bucket,
                m.local_path,
                m.timestamp,
                if m.is_outgoing { 1 } else { 0 },
                m.status as i64,
                m.thumb_path,
                sealed_enc_params,
                sealed_msg_info,
                m.lat as i64,
                m.lon as i64,
                m.duration as i64,
                if resolved_sender_is_good || m.is_outgoing { 1 } else { 0 },
                if clear_placeholder_body { 1 } else { 0 },
            ],
        )?;

        // Keep chat's last_message_text / last_message_time fresh automatically!
        let preview = message_preview_text(m.media_type, &m.body, &m.msg_info);
        let sealed_preview = self.seal_field(&preview)?;
        let unread_delta = if was_inserted && increment_unread && !m.is_outgoing {
            1
        } else {
            0
        };
        self.conn.execute(
            r#"
            UPDATE chats
            SET last_message_text = ?2,
                last_message_sender = ?3,
                last_message_time = ?4,
                unread_count = unread_count + ?5
            WHERE id = ?1 AND last_message_time <= ?4
            "#,
            params![
                m.chat_id,
                sealed_preview,
                resolved_sender,
                m.timestamp,
                unread_delta,
            ],
        )?;
        Ok(was_inserted)
    }

    pub fn update_message_status(&self, token: u64, status: i8) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE messages SET status = MAX(status, ?2) WHERE token = ?1",
            params![token as i64, status as i64],
        )?;
        Ok(())
    }

    pub fn resolve_phone_by_mid(&self, mid: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT phone_number FROM contacts WHERE member_id = ?1 AND phone_number != '' AND phone_number NOT LIKE '%=' LIMIT 1",
                params![mid],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn resolve_mid_by_phone(&self, phone: &str) -> Option<String> {
        let clean = phone.trim_start_matches('+');
        if clean.is_empty() {
            return None;
        }
        self.conn
            .query_row(
                "SELECT member_id FROM contacts WHERE (phone_number = ?1 OR id = ?1 OR LTRIM(phone_number, '+') = ?2 OR LTRIM(id, '+') = ?2) AND member_id != '' LIMIT 1",
                params![phone, clean],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    /// Resolves the canonical 1:1 `chat_id` for an incoming/outgoing peer message, preferring any
    /// already-existing chat row (which may be keyed by either `peer:<emid>` or `peer:+<phone>`).
    pub fn resolve_peer_chat_id(&self, phone_or_id: &str, emid: &str) -> String {
        let mut keys: Vec<String> = Vec::new();
        let mut push_key = |v: &str| {
            let trimmed = v.trim();
            if !trimmed.is_empty() && !keys.iter().any(|k| k == trimmed) {
                keys.push(trimmed.to_string());
            }
        };

        push_key(phone_or_id);
        let stripped = phone_or_id.trim().trim_start_matches('+');
        if !stripped.is_empty() && stripped.bytes().all(|b| b.is_ascii_digit()) {
            push_key(&format!("+{stripped}"));
            push_key(stripped);
        }
        push_key(emid);

        if !emid.is_empty() {
            if let Some(p) = self.resolve_phone_by_mid(emid) {
                push_key(&p);
                let ps = p.trim_start_matches('+');
                if !ps.is_empty() {
                    push_key(&format!("+{ps}"));
                    push_key(ps);
                }
            }
        }
        if !phone_or_id.is_empty() {
            if let Some(m) = self.resolve_mid_by_phone(phone_or_id) {
                push_key(&m);
            }
            if phone_or_id.ends_with('=') {
                if let Some(p) = self.resolve_phone_by_mid(phone_or_id) {
                    push_key(&p);
                }
            }
        }

        for k in &keys {
            let cid = format!("peer:{k}");
            if let Ok(Some(found)) = self
                .conn
                .query_row(
                    "SELECT id FROM chats WHERE is_group = 0 AND (id = ?1 OR peer_number = ?2) LIMIT 1",
                    params![cid, k],
                    |r| r.get::<_, String>(0),
                )
                .optional()
            {
                return found;
            }
        }

        let primary = if !phone_or_id.trim().is_empty() {
            phone_or_id.trim()
        } else {
            emid.trim()
        };
        format!("peer:{primary}")
    }

    pub fn update_message_token_by_seq(&self, seq: u32, real_token: u64) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE messages SET token = ?2, status = MAX(status, 1) WHERE seq = ?1 AND status = 0",
            params![seq as i64, real_token as i64],
        )?;
        Ok(())
    }

    pub fn mark_message_failed_by_seq(&self, seq: u32) -> Result<Option<String>, StorageError> {
        let chat_id = self
            .conn
            .query_row(
                "SELECT chat_id FROM messages WHERE seq = ?1 AND status = 0 LIMIT 1",
                params![seq as i64],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        if chat_id.is_some() {
            self.conn.execute(
                "UPDATE messages SET status = -1 WHERE seq = ?1 AND status = 0",
                params![seq as i64],
            )?;
        }
        Ok(chat_id)
    }

    pub fn mark_stale_pending_messages_failed(
        &self,
        older_than_ms: i64,
    ) -> Result<Vec<String>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT chat_id FROM messages WHERE status = 0 AND is_outgoing = 1 AND timestamp > 0 AND timestamp < ?1",
        )?;
        let chats: Vec<String> = stmt
            .query_map(params![older_than_ms], |r| r.get::<_, String>(0))?
            .filter_map(Result::ok)
            .collect();
        if !chats.is_empty() {
            self.conn.execute(
                "UPDATE messages SET status = -1 WHERE status = 0 AND is_outgoing = 1 AND timestamp > 0 AND timestamp < ?1",
                params![older_than_ms],
            )?;
        }
        Ok(chats)
    }

    pub fn get_message_media_meta(&self, download_id: &str) -> Option<(u8, String)> {
        let (mt, raw_enc) = self
            .conn
            .query_row(
                "SELECT media_type, enc_params_hex FROM messages WHERE download_id = ?1 LIMIT 1",
                params![download_id],
                |r| Ok((r.get::<_, i64>(0)? as u8, r.get::<_, String>(1)?)),
            )
            .optional()
            .ok()
            .flatten()?;
        let enc = self.unseal_field(&raw_enc).ok()?;
        Some((mt, enc))
    }

    pub fn get_message_media_meta_ex(&self, download_id: &str) -> Option<(u8, String, u8)> {
        let (mt, raw_enc, chat_type) = self
            .conn
            .query_row(
                "SELECT m.media_type, m.enc_params_hex, COALESCE(c.chat_type, 0) FROM messages m LEFT JOIN chats c ON c.id = m.chat_id WHERE m.download_id = ?1 LIMIT 1",
                params![download_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as u8,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? as u8,
                    ))
                },
            )
            .optional()
            .ok()
            .flatten()?;
        let enc = self.unseal_field(&raw_enc).ok()?;
        Some((mt, enc, chat_type))
    }

    pub fn update_resolved_download_id(
        &self,
        old_object_id: &str,
        new_download_id: &str,
        bucket: &str,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE messages SET download_id = ?2, bucket = CASE WHEN ?3 != '' THEN ?3 ELSE bucket END WHERE download_id = ?1",
            params![old_object_id, new_download_id, bucket],
        )?;
        Ok(())
    }

    pub fn update_media_local_path(&self, download_id: &str, local_path: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE messages SET local_path = ?2 WHERE download_id = ?1",
            params![download_id, local_path],
        )?;
        self.conn.execute(
            "UPDATE contacts SET avatar_local_path = ?2 WHERE avatar_download_id = ?1",
            params![download_id, local_path],
        )?;
        self.conn.execute(
            "UPDATE chats SET avatar_local_path = ?2 WHERE avatar_download_id = ?1",
            params![download_id, local_path],
        )?;
        self.conn.execute(
            "UPDATE chats SET avatar_local_path = ?2 WHERE is_group = 0 AND avatar_local_path = '' AND EXISTS (SELECT 1 FROM contacts k WHERE (k.phone_number = chats.peer_number OR k.member_id = chats.peer_number OR k.id = chats.peer_number) AND k.avatar_download_id = ?1)",
            params![download_id, local_path],
        )?;
        self.conn.execute(
            "UPDATE account SET avatar_local_path = ?2 WHERE avatar_download_id = ?1",
            params![download_id, local_path],
        )?;
        Ok(())
    }

    pub fn set_chat_muted(&self, chat_id: &str, muted: bool) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE chats SET is_muted = ?2 WHERE id = ?1",
            params![chat_id, if muted { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn set_chat_pinned(&self, chat_id: &str, pinned: bool) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE chats SET is_pinned = ?2 WHERE id = ?1",
            params![chat_id, if pinned { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn mark_chat_read(&self, chat_id: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE chats SET unread_count = 0 WHERE id = ?1",
            params![chat_id],
        )?;
        Ok(())
    }

    pub fn list_chats(&self) -> Result<Vec<ChatRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT c.id, c.is_group, c.group_id, c.peer_number,
                   COALESCE(
                       NULLIF(c.name, ''),
                       NULLIF((SELECT name FROM contacts WHERE phone_number = c.peer_number OR member_id = c.peer_number OR LTRIM(phone_number, '+') = LTRIM(c.peer_number, '+') LIMIT 1), ''),
                       CASE WHEN c.chat_type = 4 THEN 'My Notes' WHEN c.is_group != 0 AND c.group_id != 0 THEN 'Group #' || c.group_id ELSE NULL END,
                       NULLIF(c.peer_number, ''),
                       c.id
                   ),
                   COALESCE(
                       NULLIF(c.avatar_download_id, ''),
                       NULLIF((SELECT avatar_download_id FROM contacts WHERE (phone_number = c.peer_number OR member_id = c.peer_number OR id = c.peer_number) AND avatar_download_id != '' LIMIT 1), ''),
                       ''
                   ),
                   c.avatar_local_path,
                   c.last_message_text, c.last_message_sender, c.last_message_time,
                   c.unread_count, c.is_muted, c.is_pinned,
                   MAX(c.member_count, (SELECT COUNT(*) FROM participants p WHERE p.chat_id = c.id)),
                   c.chat_type,
                   c.pinned_message_token,
                   c.is_archived
            FROM chats c
            ORDER BY c.is_pinned DESC, c.last_message_time DESC, c.name COLLATE NOCASE ASC
            "#,
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ChatRecord {
                id: r.get(0)?,
                is_group: r.get::<_, i64>(1)? != 0,
                group_id: r.get::<_, i64>(2)? as u64,
                peer_number: r.get(3)?,
                name: r.get(4)?,
                avatar_download_id: r.get(5)?,
                avatar_local_path: r.get(6)?,
                last_message_text: r.get(7)?,
                last_message_sender: r.get(8)?,
                last_message_time: r.get(9)?,
                unread_count: r.get(10)?,
                is_muted: r.get::<_, i64>(11)? != 0,
                is_pinned: r.get::<_, i64>(12)? != 0,
                member_count: r.get(13)?,
                chat_type: r.get::<_, i64>(14)? as u8,
                pinned_message_token: r.get::<_, i64>(15)? as u64,
                is_archived: r.get::<_, i64>(16)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            let mut chat = row?;
            chat.last_message_text = self.unseal_field(&chat.last_message_text)?;
            if !chat.is_group && chat.chat_type != 4 && is_low_quality_name(&chat.name) {
                let resolved = self.resolve_display_name(&chat.peer_number, &chat.name);
                if !is_low_quality_name(&resolved) {
                    chat.name = resolved;
                }
            }
            if !chat.last_message_sender.is_empty()
                && chat.last_message_sender != "You"
                && is_low_quality_name(&chat.last_message_sender)
            {
                let resolved = self.resolve_display_name(&chat.last_message_sender, "");
                if !is_low_quality_name(&resolved) {
                    chat.last_message_sender = resolved;
                }
            }
            out.push(chat);
        }
        Ok(out)
    }

    fn map_message_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<MessageRecord> {
        Ok(MessageRecord {
            token: r.get::<_, i64>(0)? as u64,
            seq: r.get::<_, i64>(1)? as u32,
            chat_id: r.get(2)?,
            sender_id: r.get(3)?,
            sender_name: r.get(4)?,
            body: r.get(5)?,
            media_type: r.get::<_, i64>(6)? as u8,
            download_id: r.get(7)?,
            bucket: r.get(8)?,
            local_path: r.get(9)?,
            timestamp: r.get(10)?,
            is_outgoing: r.get::<_, i64>(11)? != 0,
            status: r.get::<_, i64>(12)? as i8,
            thumb_path: r.get(13)?,
            enc_params_hex: r.get(14)?,
            msg_info: r.get(15)?,
            lat: r.get::<_, i64>(16)? as i32,
            lon: r.get::<_, i64>(17)? as i32,
            duration: r.get::<_, i64>(18)? as u32,
            is_edited: r.get::<_, i64>(19).unwrap_or(0) != 0,
            is_pinned: r.get::<_, i64>(20).unwrap_or(0) != 0,
            reactions: r.get::<_, String>(21).unwrap_or_default(),
            note_checked: r.get::<_, i64>(22).unwrap_or(0) != 0,
            is_deleted_remotely: r.get::<_, i64>(23).unwrap_or(0) != 0,
            edit_history: r.get::<_, String>(24).unwrap_or_default(),
        })
    }

    pub fn list_messages(
        &self,
        chat_id: &str,
        limit: i64,
        before_timestamp: Option<i64>,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let mut stmt = if before_timestamp.is_some() {
            self.conn.prepare(
                r#"
                SELECT m.token, m.seq, m.chat_id, m.sender_id,
                       COALESCE(NULLIF(m.sender_name, ''), NULLIF((SELECT name FROM contacts WHERE phone_number = m.sender_id OR member_id = m.sender_id LIMIT 1), ''), NULLIF((SELECT name FROM participants WHERE chat_id = m.chat_id AND (phone_number = m.sender_id OR member_id = m.sender_id) LIMIT 1), ''), m.sender_id),
                       m.body, m.media_type, m.download_id, m.bucket, m.local_path, m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex, m.msg_info, m.lat, m.lon, m.duration,
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
                FROM messages m
                WHERE m.chat_id = ?1 AND m.timestamp < ?2
                ORDER BY m.timestamp DESC, m.token DESC
                LIMIT ?3
                "#,
            )?
        } else {
            self.conn.prepare(
                r#"
                SELECT m.token, m.seq, m.chat_id, m.sender_id,
                       COALESCE(NULLIF(m.sender_name, ''), NULLIF((SELECT name FROM contacts WHERE phone_number = m.sender_id OR member_id = m.sender_id LIMIT 1), ''), NULLIF((SELECT name FROM participants WHERE chat_id = m.chat_id AND (phone_number = m.sender_id OR member_id = m.sender_id) LIMIT 1), ''), m.sender_id),
                       m.body, m.media_type, m.download_id, m.bucket, m.local_path, m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex, m.msg_info, m.lat, m.lon, m.duration,
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
                FROM messages m
                WHERE m.chat_id = ?1
                ORDER BY m.timestamp DESC, m.token DESC
                LIMIT ?2
                "#,
            )?
        };

        let mut out = Vec::new();
        if let Some(before) = before_timestamp {
            let rows = stmt.query_map(params![chat_id, before, limit], Self::map_message_row)?;
            for row in rows {
                out.push(self.unseal_message(row?)?);
            }
        } else {
            let rows = stmt.query_map(params![chat_id, limit], Self::map_message_row)?;
            for row in rows {
                out.push(self.unseal_message(row?)?);
            }
        }
        // Return chronological order (oldest -> newest) for chat view
        out.reverse();
        for msg in &mut out {
            if !msg.is_outgoing && is_low_quality_name(&msg.sender_name) && !msg.sender_id.is_empty() {
                let resolved = self.resolve_display_name(&msg.sender_id, &msg.sender_name);
                if !is_low_quality_name(&resolved) {
                    msg.sender_name = resolved;
                }
            }
        }
        Ok(out)
    }

    /// Queries shared media (`"media"`), files (`"files"`), or links (`"links"`) for the Chat Info / Profile panel.
    pub fn list_chat_media(
        &self,
        chat_id: &str,
        kind: &str,
        limit: i64,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let cap = limit.clamp(1, 200) as usize;
        if kind == "links" {
            let mut stmt = self.conn.prepare(
                r#"
                SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                       m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                       m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                       m.msg_info, m.lat, m.lon, m.duration,
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
                FROM messages m
                WHERE m.chat_id = ?1 AND (m.media_type = 8 OR m.body != '')
                ORDER BY m.timestamp DESC, m.token DESC
                "#,
            )?;
            let rows = stmt.query_map(params![chat_id], Self::map_message_row)?;
            let mut out = Vec::new();
            for row in rows {
                let msg = self.unseal_message(row?)?;
                if msg.media_type == 8
                    || msg.body.contains("http://")
                    || msg.body.contains("https://")
                {
                    out.push(msg);
                    if out.len() >= cap {
                        break;
                    }
                }
            }
            return Ok(out);
        }
        let filter_sql = match kind {
            "files" => "m.media_type = 10",
            _ => "m.media_type IN (1, 3, 6, 11, 14)",
        };
        let sql = format!(
            r#"
            SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                   m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                   m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                   m.msg_info, m.lat, m.lon, m.duration,
                   m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
            FROM messages m
            WHERE m.chat_id = ?1 AND {filter_sql}
            ORDER BY m.timestamp DESC, m.token DESC
            LIMIT ?2
            "#
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![chat_id, cap as i64], Self::map_message_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(self.unseal_message(row?)?);
        }
        Ok(out)
    }

    /// Searches messages within a single chat (Unicode case-insensitive substring match on decrypted body/msg_info).
    pub fn search_messages(
        &self,
        chat_id: &str,
        query: &str,
        limit: i64,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let cap = limit.clamp(1, 200) as usize;
        let mut stmt = self.conn.prepare(
            r#"
            SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                   m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                   m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                   m.msg_info, m.lat, m.lon, m.duration,
                   m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
            FROM messages m
            WHERE m.chat_id = ?1 AND (m.body != '' OR m.msg_info != '')
            ORDER BY m.timestamp DESC, m.token DESC
            "#,
        )?;
        let rows = stmt.query_map(params![chat_id], Self::map_message_row)?;
        let mut out = Vec::new();
        for row in rows {
            let msg = self.unseal_message(row?)?;
            if msg.body.to_lowercase().contains(&q) || msg.msg_info.to_lowercase().contains(&q) {
                out.push(msg);
                if out.len() >= cap {
                    break;
                }
            }
        }
        out.reverse();
        Ok(out)
    }

    /// Searches messages across ALL chats (Unicode case-insensitive match on decrypted body/msg_info).
    pub fn search_all_messages(
        &self,
        query: &str,
        limit: i64,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let cap = limit.clamp(1, 200) as usize;
        let mut stmt = self.conn.prepare(
            r#"
            SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                   m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                   m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                   m.msg_info, m.lat, m.lon, m.duration,
                   m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
            FROM messages m
            WHERE m.body != '' OR m.msg_info != ''
            ORDER BY m.timestamp DESC, m.token DESC
            "#,
        )?;
        let rows = stmt.query_map([], Self::map_message_row)?;
        let mut out = Vec::new();
        for row in rows {
            let msg = self.unseal_message(row?)?;
            if msg.body.to_lowercase().contains(&q) || msg.msg_info.to_lowercase().contains(&q) {
                out.push(msg);
                if out.len() >= cap {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub fn get_message_by_token(&self, token: u64) -> Option<MessageRecord> {
        let row = self
            .conn
            .query_row(
                r#"
                SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                       m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                       m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                       m.msg_info, m.lat, m.lon, m.duration,
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked, m.is_deleted_remotely, m.edit_history
                FROM messages m
                WHERE m.token = ?1
                LIMIT 1
                "#,
                params![token as i64],
                Self::map_message_row,
            )
            .optional()
            .ok()
            .flatten()?;
        self.unseal_message(row).ok()
    }

    pub fn find_chat_id_by_message_token(&self, token: u64) -> Option<String> {
        self.conn
            .query_row(
                "SELECT chat_id FROM messages WHERE token = ?1 LIMIT 1",
                params![token as i64],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_last_message_token(&self, chat_id: &str) -> Option<u64> {
        self.conn
            .query_row(
                "SELECT token FROM messages WHERE chat_id = ?1 ORDER BY timestamp DESC, token DESC LIMIT 1",
                params![chat_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .ok()
            .flatten()
            .map(|v| v as u64)
    }

    pub fn mark_chat_messages_seen(
        &self,
        chat_id: &str,
        up_to_token: u64,
    ) -> Result<(), StorageError> {
        if up_to_token > 0 {
            self.conn.execute(
                "UPDATE messages SET status = 3 WHERE chat_id = ?1 AND is_outgoing = 1 AND status < 3 AND token <= ?2",
                params![chat_id, up_to_token as i64],
            )?;
        } else {
            self.conn.execute(
                "UPDATE messages SET status = 3 WHERE chat_id = ?1 AND is_outgoing = 1 AND status < 3",
                params![chat_id],
            )?;
        }
        Ok(())
    }

    fn refresh_chat_last_message(&self, chat_id: &str) -> Result<(), StorageError> {
        let latest = self
            .conn
            .query_row(
                "SELECT body, msg_info, media_type, sender_name, timestamp FROM messages WHERE chat_id = ?1 ORDER BY timestamp DESC, token DESC LIMIT 1",
                params![chat_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? as u8,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()?;
        if let Some((raw_body, raw_info, mt, sender, ts)) = latest {
            let body = self.unseal_field(&raw_body)?;
            let msg_info = self.unseal_field(&raw_info)?;
            let preview = message_preview_text(mt, &body, &msg_info);
            let sealed_preview = self.seal_field(&preview)?;
            self.conn.execute(
                "UPDATE chats SET last_message_text = ?2, last_message_sender = ?3, last_message_time = ?4 WHERE id = ?1",
                params![chat_id, sealed_preview, sender, ts],
            )?;
        } else {
            self.conn.execute(
                "UPDATE chats SET last_message_text = '', last_message_sender = '', last_message_time = 0 WHERE id = ?1",
                params![chat_id],
            )?;
        }
        Ok(())
    }

    fn append_edit_history_entry(&self, token: u64, previous_body: &str) -> Result<(), StorageError> {
        let raw_hist: String = self
            .conn
            .query_row(
                "SELECT edit_history FROM messages WHERE token = ?1",
                params![token as i64],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_default();
        let cur_hist = self.unseal_field(&raw_hist)?;
        let mut entries: Vec<serde_json::Value> =
            serde_json::from_str(&cur_hist).unwrap_or_default();
        let edited_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        if entries
            .last()
            .and_then(|v| v.get("body"))
            .and_then(|b| b.as_str())
            != Some(previous_body)
        {
            entries.push(serde_json::json!({
                "body": previous_body,
                "edited_at": edited_at,
            }));
            if entries.len() > 25 {
                let drop_n = entries.len() - 25;
                entries.drain(0..drop_n);
            }
            let next_json = serde_json::to_string(&entries).unwrap_or_default();
            let sealed_hist = self.seal_field(&next_json)?;
            self.conn.execute(
                "UPDATE messages SET is_edited = 1, edit_history = ?2 WHERE token = ?1",
                params![token as i64, sealed_hist],
            )?;
        }
        Ok(())
    }

    pub fn edit_message(&self, token: u64, new_body: &str) -> Result<Option<String>, StorageError> {
        let chat_id = self.find_chat_id_by_message_token(token);
        if let Some(ref cid) = chat_id {
            if self.get_meta_bool("morphe_keep_edit_history", true) {
                if let Some(prev) = self.get_message_by_token(token) {
                    if !prev.body.is_empty() && prev.body != new_body {
                        let _ = self.append_edit_history_entry(token, &prev.body);
                    }
                }
            }
            let sealed_body = self.seal_field(new_body)?;
            self.conn.execute(
                "UPDATE messages SET body = ?2, is_edited = 1 WHERE token = ?1",
                params![token as i64, sealed_body],
            )?;
            let _ = self.refresh_chat_last_message(cid);
        }
        Ok(chat_id)
    }

    pub fn mark_message_deleted_remotely(
        &self,
        token: u64,
    ) -> Result<Option<String>, StorageError> {
        let chat_id = self.find_chat_id_by_message_token(token);
        if chat_id.is_some() {
            self.conn.execute(
                "UPDATE messages SET is_deleted_remotely = 1 WHERE token = ?1",
                params![token as i64],
            )?;
        }
        Ok(chat_id)
    }

    pub fn delete_message(&self, token: u64) -> Result<Option<String>, StorageError> {
        let chat_id = self.find_chat_id_by_message_token(token);
        if let Some(ref cid) = chat_id {
            self.conn.execute("DELETE FROM messages WHERE token = ?1", params![token as i64])?;
            let _ = self.conn.execute(
                "UPDATE chats SET pinned_message_token = 0 WHERE id = ?1 AND pinned_message_token = ?2",
                params![cid, token as i64],
            );
            let _ = self.refresh_chat_last_message(cid);
        }
        Ok(chat_id)
    }

    pub fn toggle_message_reaction(
        &self,
        token: u64,
        emoji: &str,
        actor: &str,
    ) -> Result<Option<String>, StorageError> {
        let Some(msg) = self.get_message_by_token(token) else {
            return Ok(None);
        };
        let mut map: std::collections::BTreeMap<String, Vec<String>> =
            serde_json::from_str(&msg.reactions).unwrap_or_default();
        let entry = map.entry(emoji.to_string()).or_default();
        if let Some(pos) = entry.iter().position(|x| x == actor) {
            entry.remove(pos);
        } else {
            entry.push(actor.to_string());
        }
        map.retain(|_, v| !v.is_empty());
        let json = if map.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&map).unwrap_or_default()
        };
        let sealed_reactions = self.seal_field(&json)?;
        self.conn.execute(
            "UPDATE messages SET reactions = ?2 WHERE token = ?1",
            params![token as i64, sealed_reactions],
        )?;
        Ok(Some(msg.chat_id))
    }

    pub fn set_message_reaction(
        &self,
        token: u64,
        emoji: &str,
        actor: &str,
        active: bool,
    ) -> Result<Option<String>, StorageError> {
        let Some(msg) = self.get_message_by_token(token) else {
            return Ok(None);
        };
        let mut map: std::collections::BTreeMap<String, Vec<String>> =
            serde_json::from_str(&msg.reactions).unwrap_or_default();
        if active {
            let entry = map.entry(emoji.to_string()).or_default();
            if !entry.iter().any(|x| x == actor) {
                entry.push(actor.to_string());
            }
        } else if let Some(entry) = map.get_mut(emoji) {
            entry.retain(|x| x != actor);
        }
        map.retain(|_, v| !v.is_empty());
        let json = if map.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&map).unwrap_or_default()
        };
        let sealed_reactions = self.seal_field(&json)?;
        self.conn.execute(
            "UPDATE messages SET reactions = ?2 WHERE token = ?1",
            params![token as i64, sealed_reactions],
        )?;
        Ok(Some(msg.chat_id))
    }

    pub fn set_message_pinned(
        &self,
        chat_id: &str,
        token: u64,
        pinned: bool,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE messages SET is_pinned = 0 WHERE chat_id = ?1",
            params![chat_id],
        )?;
        if pinned && token > 0 {
            self.conn.execute(
                "UPDATE messages SET is_pinned = 1 WHERE token = ?1",
                params![token as i64],
            )?;
            self.conn.execute(
                "UPDATE chats SET pinned_message_token = ?2 WHERE id = ?1",
                params![chat_id, token as i64],
            )?;
        } else {
            self.conn.execute(
                "UPDATE chats SET pinned_message_token = 0 WHERE id = ?1",
                params![chat_id],
            )?;
        }
        Ok(())
    }

    pub fn toggle_note_checked(&self, token: u64) -> Result<Option<String>, StorageError> {
        let Some(msg) = self.get_message_by_token(token) else {
            return Ok(None);
        };
        let next = if msg.note_checked { 0 } else { 1 };
        self.conn.execute(
            "UPDATE messages SET note_checked = ?2 WHERE token = ?1",
            params![token as i64, next],
        )?;
        Ok(Some(msg.chat_id))
    }

    pub fn vote_poll(
        &self,
        token: u64,
        option_index: usize,
        voter: &str,
    ) -> Result<Option<String>, StorageError> {
        let Some(msg) = self.get_message_by_token(token) else {
            return Ok(None);
        };
        let mut v: serde_json::Value =
            serde_json::from_str(&msg.msg_info).unwrap_or_else(|_| serde_json::json!({}));
        let poll_obj = if v.get("poll").and_then(|x| x.as_object()).is_some() {
            v.get_mut("poll").unwrap()
        } else {
            &mut v
        };
        let options_key = if poll_obj.get("options").and_then(|x| x.as_array()).is_some() {
            "options"
        } else if poll_obj.get("Options").and_then(|x| x.as_array()).is_some() {
            "Options"
        } else {
            return Ok(Some(msg.chat_id));
        };
        if let Some(arr) = poll_obj.get_mut(options_key).and_then(|x| x.as_array_mut()) {
            if option_index < arr.len() {
                // Toggle voter in `voters` list on the chosen option
                for (idx, item) in arr.iter_mut().enumerate() {
                    if let Some(obj) = item.as_object_mut() {
                        let voters = obj
                            .entry("voters".to_string())
                            .or_insert_with(|| serde_json::json!([]));
                        if let Some(va) = voters.as_array_mut() {
                            if idx == option_index {
                                if let Some(pos) = va.iter().position(|x| x.as_str() == Some(voter)) {
                                    va.remove(pos);
                                } else {
                                    va.push(serde_json::Value::String(voter.to_string()));
                                }
                            } else if let Some(pos) = va.iter().position(|x| x.as_str() == Some(voter)) {
                                va.remove(pos);
                            }
                            let count = va.len() as i64;
                            obj.insert("votes".to_string(), serde_json::json!(count));
                            obj.insert("count".to_string(), serde_json::json!(count));
                        }
                    }
                }
            }
        }
        let updated = serde_json::to_string(&v).unwrap_or(msg.msg_info);
        let sealed_info = self.seal_field(&updated)?;
        self.conn.execute(
            "UPDATE messages SET msg_info = ?2 WHERE token = ?1",
            params![token as i64, sealed_info],
        )?;
        Ok(Some(msg.chat_id))
    }

    pub fn list_muted_group_ids(&self) -> Vec<u64> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT group_id FROM chats WHERE is_group = 1 AND is_muted = 1 AND group_id > 0")
        else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get::<_, i64>(0))
            .ok()
            .map(|rows| rows.filter_map(Result::ok).map(|v| v as u64).collect())
            .unwrap_or_default()
    }

    pub fn list_blocked_numbers(&self) -> Vec<String> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT COALESCE(NULLIF(phone_number, ''), id) FROM contacts WHERE is_blocked = 1")
        else {
            return Vec::new();
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .ok()
            .map(|rows| rows.filter_map(Result::ok).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default()
    }

    pub fn clear_chat_history(&self, chat_id: &str) -> Result<(), StorageError> {
        self.conn.execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])?;
        self.conn.execute(
            "UPDATE chats SET last_message_text = '', last_message_sender = '', unread_count = 0, pinned_message_token = 0 WHERE id = ?1",
            params![chat_id],
        )?;
        Ok(())
    }

    pub fn delete_chat(&self, chat_id: &str) -> Result<(), StorageError> {
        self.conn.execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])?;
        self.conn.execute("DELETE FROM participants WHERE chat_id = ?1", params![chat_id])?;
        self.conn.execute("DELETE FROM chats WHERE id = ?1", params![chat_id])?;
        Ok(())
    }

    pub fn set_chat_archived(&self, chat_id: &str, archived: bool) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE chats SET is_archived = ?2 WHERE id = ?1",
            params![chat_id, if archived { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn rename_chat(&self, chat_id: &str, new_name: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE chats SET name = ?2 WHERE id = ?1",
            params![chat_id, new_name],
        )?;
        Ok(())
    }

    pub fn remove_participant(&self, chat_id: &str, member_id_or_phone: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "DELETE FROM participants WHERE chat_id = ?1 AND (member_id = ?2 OR phone_number = ?2)",
            params![chat_id, member_id_or_phone],
        )?;
        Ok(())
    }

    pub fn rename_contact(&self, id_or_phone: &str, new_name: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE contacts SET name = ?2 WHERE id = ?1 OR phone_number = ?1 OR member_id = ?1",
            params![id_or_phone, new_name],
        )?;
        self.conn.execute(
            "UPDATE chats SET name = ?2 WHERE is_group = 0 AND (peer_number = ?1 OR id = 'peer:' || ?1)",
            params![id_or_phone, new_name],
        )?;
        Ok(())
    }

    pub fn set_contact_blocked(&self, id_or_phone: &str, blocked: bool) -> Result<(), StorageError> {
        let flag = if blocked { 1 } else { 0 };
        let updated = self.conn.execute(
            "UPDATE contacts SET is_blocked = ?2 WHERE id = ?1 OR phone_number = ?1 OR member_id = ?1",
            params![id_or_phone, flag],
        )?;
        if updated == 0 && !id_or_phone.is_empty() {
            let _ = self.conn.execute(
                "INSERT OR IGNORE INTO contacts (id, phone_number, member_id, name, avatar_download_id, is_blocked) VALUES (?1, ?1, '', '', '', ?2)",
                params![id_or_phone, flag],
            );
        }
        Ok(())
    }

    pub fn list_participants(&self, chat_id: &str) -> Result<Vec<ParticipantRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT p.chat_id, p.member_id,
                   COALESCE(NULLIF(p.phone_number, ''), NULLIF((SELECT phone_number FROM contacts WHERE member_id = p.member_id AND phone_number != '' LIMIT 1), ''), ''),
                   COALESCE(NULLIF(p.name, ''), NULLIF((SELECT name FROM contacts WHERE phone_number = p.phone_number OR member_id = p.member_id LIMIT 1), ''), NULLIF(p.phone_number, ''), p.member_id),
                   p.role,
                   COALESCE(NULLIF(p.avatar_download_id, ''), NULLIF((SELECT avatar_download_id FROM contacts WHERE (phone_number = p.phone_number AND p.phone_number != '') OR member_id = p.member_id LIMIT 1), ''), ''),
                   COALESCE(NULLIF((SELECT avatar_local_path FROM contacts WHERE ((phone_number = p.phone_number AND p.phone_number != '') OR member_id = p.member_id) AND avatar_local_path != '' LIMIT 1), ''), '')
            FROM participants p
            WHERE p.chat_id = ?1
            ORDER BY p.role DESC, 4 COLLATE NOCASE ASC
            "#,
        )?;
        let rows = stmt.query_map(params![chat_id], |r| {
            Ok(ParticipantRecord {
                chat_id: r.get(0)?,
                member_id: r.get(1)?,
                phone_number: r.get(2)?,
                name: r.get(3)?,
                role: r.get::<_, i64>(4)? as u32,
                avatar_download_id: r.get(5)?,
                avatar_local_path: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn total_message_count(&self) -> usize {
        self.conn
            .query_row("SELECT COUNT(*) FROM messages", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize
    }

    pub fn latest_message_token(&self) -> Option<u64> {
        let tok = self
            .conn
            .query_row("SELECT MAX(token) FROM messages", [], |r| {
                r.get::<_, Option<i64>>(0)
            })
            .ok()
            .flatten()? as u64;
        if tok == 1 || (tok >> 32) != 0 {
            Some(tok)
        } else {
            None
        }
    }

    pub fn list_contacts(&self) -> Result<Vec<ContactRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, phone_number, member_id, name, avatar_download_id, avatar_local_path, is_blocked
            FROM contacts
            WHERE (name != '' AND name NOT LIKE '%=')
               OR (phone_number != '' AND phone_number NOT LIKE '%=')
            ORDER BY CASE WHEN name != '' THEN 0 ELSE 1 END, name COLLATE NOCASE ASC, phone_number ASC
            "#,
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ContactRecord {
                id: r.get(0)?,
                phone_number: r.get(1)?,
                member_id: r.get(2)?,
                name: r.get(3)?,
                avatar_download_id: r.get(4)?,
                avatar_local_path: r.get(5)?,
                is_blocked: r.get::<_, i64>(6).unwrap_or(0) != 0,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Idempotent startup auto-repair for `vitter.db`:
    /// 1. Strips Viber MIDs mistakenly stored in `contacts.phone_number` (moving them to `member_id`).
    /// 2. Merges cross-duplicate contacts (`c1.id == c2.member_id` or matching normalized phone),
    ///    always preserving real human names over phone numbers or MIDs.
    /// 3. Deletes empty phantom 1:1 chats left over from old `OP 413` responses and merges duplicate
    ///    `peer:<mid>` + `peer:<phone>` chats for the same contact.
    /// 4. Repairs low-quality (phone/MID/empty) names on 1:1 `chats`, `messages.sender_name`,
    ///    `chats.last_message_sender`, and `participants.name` from the deduplicated `contacts` table.
    pub fn repair_contacts_and_chat_names(&self) -> Result<(), StorageError> {
        self.begin_transaction()?;
        let res = self.repair_contacts_and_chat_names_inner();
        match res {
            Ok(()) => self.commit_transaction(),
            Err(e) => {
                let _ = self.rollback_transaction();
                Err(e)
            }
        }
    }

    fn repair_contacts_and_chat_names_inner(&self) -> Result<(), StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, phone_number, member_id, name, avatar_download_id, avatar_local_path, is_blocked FROM contacts",
        )?;
        let mut all_contacts: Vec<ContactRecord> = stmt
            .query_map([], |r| {
                Ok(ContactRecord {
                    id: r.get(0)?,
                    phone_number: r.get(1)?,
                    member_id: r.get(2)?,
                    name: r.get(3)?,
                    avatar_download_id: r.get(4)?,
                    avatar_local_path: r.get(5).unwrap_or_default(),
                    is_blocked: r.get::<_, i64>(6).unwrap_or(0) != 0,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        drop(stmt);

        for c in &mut all_contacts {
            if is_viber_mid(&c.phone_number) {
                if c.member_id.trim().is_empty() {
                    c.member_id = c.phone_number.trim().to_string();
                }
                c.phone_number.clear();
            }
            if is_viber_mid(&c.id) && c.member_id.trim().is_empty() {
                c.member_id = c.id.trim().to_string();
            }
            if c.phone_number.trim().is_empty() && is_phone_like(&c.id) {
                c.phone_number = c.id.trim().to_string();
            }
            if is_viber_mid(&c.name) {
                c.name.clear();
            }
        }

        // Union-Find clustering across id, member_id, and normalized phone digits.
        let n = all_contacts.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        }
        fn union(parent: &mut [usize], a: usize, b: usize) {
            let ra = find(parent, a);
            let rb = find(parent, b);
            if ra != rb {
                parent[rb] = ra;
            }
        }

        let mut key_owner: std::collections::HashMap<String, usize> =
            std::collections::HashMap::with_capacity(n * 3);
        for (idx, c) in all_contacts.iter().enumerate() {
            let mut keys: Vec<String> = Vec::new();
            if !c.id.trim().is_empty() {
                keys.push(format!("raw:{}", c.id.trim()));
                let d = normalize_phone_digits(&c.id);
                if !d.is_empty() {
                    keys.push(format!("ph:{d}"));
                }
            }
            if !c.member_id.trim().is_empty() {
                keys.push(format!("mid:{}", c.member_id.trim()));
                keys.push(format!("raw:{}", c.member_id.trim()));
            }
            if !c.phone_number.trim().is_empty() {
                keys.push(format!("raw:{}", c.phone_number.trim()));
                let d = normalize_phone_digits(&c.phone_number);
                if !d.is_empty() {
                    keys.push(format!("ph:{d}"));
                }
            }
            for k in keys {
                if let Some(&prev) = key_owner.get(&k) {
                    union(&mut parent, prev, idx);
                } else {
                    key_owner.insert(k, idx);
                }
            }
        }

        let mut clusters: std::collections::HashMap<usize, Vec<usize>> =
            std::collections::HashMap::new();
        for idx in 0..n {
            let r = find(&mut parent, idx);
            clusters.entry(r).or_default().push(idx);
        }

        for indices in clusters.values() {
            let needs_rewrite = indices.len() > 1
                || indices.iter().any(|&i| {
                    let c = &all_contacts[i];
                    c.phone_number.ends_with('=')
                        || (c.phone_number.is_empty() && is_phone_like(&c.id))
                        || is_viber_mid(&c.name)
                });
            if !needs_rewrite {
                continue;
            }
            let mut best_phone = String::new();
            let mut best_mid = String::new();
            let mut best_name = String::new();
            let mut best_av_dl = String::new();
            let mut best_av_local = String::new();
            let mut blocked = false;

            for &i in indices {
                let c = &all_contacts[i];
                if !c.phone_number.is_empty() && !is_viber_mid(&c.phone_number) {
                    if best_phone.is_empty()
                        || (c.phone_number.starts_with('+') && !best_phone.starts_with('+'))
                    {
                        best_phone = c.phone_number.clone();
                    }
                }
                if !c.member_id.is_empty() && best_mid.is_empty() {
                    best_mid = c.member_id.clone();
                }
                let candidate_name = c.name.trim();
                if !candidate_name.is_empty() {
                    if is_low_quality_name(&best_name) && !is_low_quality_name(candidate_name) {
                        best_name = candidate_name.to_string();
                    } else if best_name.is_empty() {
                        best_name = candidate_name.to_string();
                    }
                }
                if !c.avatar_download_id.is_empty() && best_av_dl.is_empty() {
                    best_av_dl = c.avatar_download_id.clone();
                }
                if !c.avatar_local_path.is_empty() && best_av_local.is_empty() {
                    best_av_local = c.avatar_local_path.clone();
                }
                if c.is_blocked {
                    blocked = true;
                }
            }

            let canonical_id = if !best_phone.is_empty() {
                best_phone.clone()
            } else if !best_mid.is_empty() {
                best_mid.clone()
            } else {
                all_contacts[indices[0]].id.clone()
            };

            for &i in indices {
                let old_id = &all_contacts[i].id;
                if old_id != &canonical_id {
                    let _ = self
                        .conn
                        .execute("DELETE FROM contacts WHERE id = ?1", params![old_id]);
                }
            }
            self.conn.execute(
                r#"
                INSERT INTO contacts (id, phone_number, member_id, name, avatar_download_id, avatar_local_path, is_blocked)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(id) DO UPDATE SET
                    phone_number = excluded.phone_number,
                    member_id = excluded.member_id,
                    name = excluded.name,
                    avatar_download_id = excluded.avatar_download_id,
                    avatar_local_path = excluded.avatar_local_path,
                    is_blocked = excluded.is_blocked
                "#,
                params![
                    canonical_id,
                    best_phone,
                    best_mid,
                    best_name,
                    best_av_dl,
                    best_av_local,
                    if blocked { 1 } else { 0 },
                ],
            )?;
        }

        // Remove empty phantom 1:1 chats left over from old OP 413 bug.
        let _ = self.conn.execute(
            r#"
            DELETE FROM chats
            WHERE is_group = 0
              AND chat_type = 0
              AND last_message_time = 0
              AND last_message_text = ''
              AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.chat_id = chats.id LIMIT 1)
            "#,
            [],
        );

        // Merge duplicate 1:1 chats (`peer:<mid>` vs `peer:<phone>`) belonging to the same contact.
        let mut peer_stmt = self.conn.prepare(
            "SELECT id, peer_number, name, avatar_download_id, avatar_local_path, last_message_time, unread_count, is_muted, is_pinned, is_archived FROM chats WHERE is_group = 0 AND chat_type != 4",
        )?;
        let peer_chats: Vec<(String, String, String, String, String, i64, i64, i64, i64, i64)> =
            peer_stmt
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                })?
                .filter_map(Result::ok)
                .collect();
        drop(peer_stmt);

        let mut canonical_groups: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        for (idx, (_cid, peer, ..)) in peer_chats.iter().enumerate() {
            let canon = if let Some(phone) = self.resolve_phone_by_mid(peer) {
                let d = normalize_phone_digits(&phone);
                if !d.is_empty() {
                    format!("ph:{d}")
                } else {
                    format!("raw:{phone}")
                }
            } else {
                let d = normalize_phone_digits(peer);
                if !d.is_empty() {
                    format!("ph:{d}")
                } else {
                    format!("raw:{peer}")
                }
            };
            canonical_groups.entry(canon).or_default().push(idx);
        }

        for idxs in canonical_groups.values() {
            if idxs.len() <= 1 {
                continue;
            }
            let mut sorted = idxs.clone();
            sorted.sort_by(|&a, &b| {
                peer_chats[b]
                    .5
                    .cmp(&peer_chats[a].5)
                    .then_with(|| is_phone_like(&peer_chats[b].1).cmp(&is_phone_like(&peer_chats[a].1)))
            });
            let keep_idx = sorted[0];
            let keep_id = &peer_chats[keep_idx].0;
            let mut best_name = peer_chats[keep_idx].2.clone();
            let mut best_av_dl = peer_chats[keep_idx].3.clone();
            let mut best_av_local = peer_chats[keep_idx].4.clone();
            let mut total_unread = peer_chats[keep_idx].6;
            let mut is_muted = peer_chats[keep_idx].7;
            let mut is_pinned = peer_chats[keep_idx].8;
            let mut is_archived = peer_chats[keep_idx].9;

            for &dup_idx in &sorted[1..] {
                let dup_id = &peer_chats[dup_idx].0;
                if is_low_quality_name(&best_name) && !is_low_quality_name(&peer_chats[dup_idx].2) {
                    best_name = peer_chats[dup_idx].2.clone();
                }
                if best_av_dl.is_empty() && !peer_chats[dup_idx].3.is_empty() {
                    best_av_dl = peer_chats[dup_idx].3.clone();
                }
                if best_av_local.is_empty() && !peer_chats[dup_idx].4.is_empty() {
                    best_av_local = peer_chats[dup_idx].4.clone();
                }
                total_unread += peer_chats[dup_idx].6;
                is_muted = is_muted.max(peer_chats[dup_idx].7);
                is_pinned = is_pinned.max(peer_chats[dup_idx].8);
                is_archived = is_archived.min(peer_chats[dup_idx].9);

                let _ = self.conn.execute(
                    "UPDATE messages SET chat_id = ?1 WHERE chat_id = ?2",
                    params![keep_id, dup_id],
                );
                let _ = self
                    .conn
                    .execute("DELETE FROM chats WHERE id = ?1", params![dup_id]);
            }

            let _ = self.conn.execute(
                "UPDATE chats SET name = ?2, avatar_download_id = ?3, avatar_local_path = ?4, unread_count = ?5, is_muted = ?6, is_pinned = ?7, is_archived = ?8 WHERE id = ?1",
                params![keep_id, best_name, best_av_dl, best_av_local, total_unread, is_muted, is_pinned, is_archived],
            );
            let _ = self.refresh_chat_last_message(keep_id);
        }

        // Repair low-quality names on all 1:1 chats & chat last_message_sender.
        let mut cstmt = self.conn.prepare(
            "SELECT id, is_group, chat_type, peer_number, name, last_message_sender FROM chats",
        )?;
        let chat_rows: Vec<(String, bool, i64, String, String, String)> = cstmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, i64>(1)? != 0,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .filter_map(Result::ok)
            .collect();
        drop(cstmt);

        for (cid, is_group, chat_type, peer, cur_name, cur_last_sender) in chat_rows {
            if !is_group && chat_type != 4 && is_low_quality_name(&cur_name) {
                let resolved = self.resolve_display_name(&peer, "");
                if !is_low_quality_name(&resolved) {
                    let _ = self.conn.execute(
                        "UPDATE chats SET name = ?2 WHERE id = ?1",
                        params![cid, resolved],
                    );
                }
            }
            if !cur_last_sender.is_empty()
                && cur_last_sender != "You"
                && is_low_quality_name(&cur_last_sender)
            {
                let resolved = self.resolve_display_name(&cur_last_sender, "");
                if !is_low_quality_name(&resolved) {
                    let _ = self.conn.execute(
                        "UPDATE chats SET last_message_sender = ?2 WHERE id = ?1",
                        params![cid, resolved],
                    );
                }
            }
        }

        // Repair low-quality sender_name in messages where a real contact name exists.
        let mut sstmt = self.conn.prepare(
            "SELECT DISTINCT sender_id, sender_name FROM messages WHERE is_outgoing = 0 AND sender_id != ''",
        )?;
        let sender_pairs: Vec<(String, String)> = sstmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .filter_map(Result::ok)
            .collect();
        drop(sstmt);

        for (sid, sname) in sender_pairs {
            if is_low_quality_name(&sname) {
                let resolved = self.resolve_display_name(&sid, "");
                if !is_low_quality_name(&resolved) {
                    let _ = self.conn.execute(
                        "UPDATE messages SET sender_name = ?3 WHERE is_outgoing = 0 AND sender_id = ?1 AND sender_name = ?2",
                        params![sid, sname, resolved],
                    );
                }
            }
        }

        // Repair low-quality names in participants.
        let mut pstmt = self
            .conn
            .prepare("SELECT chat_id, member_id, phone_number, name FROM participants")?;
        let part_rows: Vec<(String, String, String, String)> = pstmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .filter_map(Result::ok)
            .collect();
        drop(pstmt);

        for (cid, mid, phone, pname) in part_rows {
            if is_low_quality_name(&pname) {
                let key = if !phone.is_empty() { &phone } else { &mid };
                let resolved = self.resolve_display_name(key, "");
                if !is_low_quality_name(&resolved) {
                    let _ = self.conn.execute(
                        "UPDATE participants SET name = ?3 WHERE chat_id = ?1 AND member_id = ?2",
                        params![cid, mid, resolved],
                    );
                }
            }
        }

        Ok(())
    }
}

/// True if `s` looks like a base64 Viber MemberID / EMID (e.g. `ABC123xyz+0=`).
pub fn is_viber_mid(s: &str) -> bool {
    let t = s.trim();
    t.len() >= 8
        && t.ends_with('=')
        && !t.contains(char::is_whitespace)
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
}

/// True if `s` is formatted as a phone number (e.g. `+375291234567`, `375 29 123-45-67`).
pub fn is_phone_like(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    let mut digits = 0usize;
    for ch in t.chars() {
        if ch.is_ascii_digit() {
            digits += 1;
        } else if !matches!(ch, '+' | '-' | ' ' | '(' | ')' | '.') {
            return false;
        }
    }
    digits >= 7
}

/// Extracts digits if `s` looks like a phone number; empty string otherwise.
pub fn normalize_phone_digits(s: &str) -> String {
    if !is_phone_like(s) {
        return String::new();
    }
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// True if `s` is empty, generic (`Unknown`, `You`, `Group #...`), a phone number, or a Viber MID/EMID.
pub fn is_low_quality_name(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || t.contains('\0') || t.contains("biz_desc") {
        return true;
    }
    if t.eq_ignore_ascii_case("unknown")
        || t.eq_ignore_ascii_case("you")
        || t.eq_ignore_ascii_case("viber user")
    {
        return true;
    }
    if t.starts_with("Group #")
        || t.starts_with("Community #")
        || t.starts_with("External:")
        || t.starts_with("pa:")
        || t.starts_with("bm:")
        || t.starts_with("peer:")
        || t.starts_with("group:")
    {
        return true;
    }
    is_viber_mid(t) || is_phone_like(t)
}

fn choose_contact_name(
    existing_name: &str,
    incoming_name: &str,
    authoritative_phonebook: bool,
) -> String {
    let ex = existing_name.trim();
    let inc = incoming_name.trim();
    if authoritative_phonebook {
        if !is_low_quality_name(inc) {
            return inc.to_string();
        }
        if !ex.is_empty() {
            return ex.to_string();
        }
        if !is_viber_mid(inc) {
            return inc.to_string();
        }
        return String::new();
    }
    // Non-authoritative source (incoming message, OP 413, OP 265, group roster):
    // NEVER overwrite a real saved name!
    if !is_low_quality_name(ex) {
        return ex.to_string();
    }
    if !is_low_quality_name(inc) {
        return inc.to_string();
    }
    if !ex.is_empty() && !is_viber_mid(ex) {
        return ex.to_string();
    }
    if !is_viber_mid(inc) {
        return inc.to_string();
    }
    String::new()
}

/// Returns true when a direct chat peer identifier looks like an official/business sender
/// (e.g. `pa:...` or alphanumeric brand/service name rather than a phone number or base64 MID).
pub fn is_business_peer_id(peer: &str) -> bool {
    let p = peer.trim();
    if p.is_empty() {
        return false;
    }
    if p.starts_with("pa:") || p.starts_with("bm:") {
        return true;
    }
    // Phone numbers (digits / optional leading '+')
    let bare = p.strip_prefix('+').unwrap_or(p);
    if !bare.is_empty() && bare.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    // Base64 Viber MemberIDs end with '=' or contain '/' or '+' and are ~12-44 chars
    if p.ends_with('=') || p.contains('/') || p.contains('+') {
        return false;
    }
    // Remaining alphanumeric / space / dot / hyphen identifiers are business/service senders
    p.chars().any(|c| c.is_alphabetic())
}

/// Extracts clean, single-line human-readable preview text for a message,
/// decoding Viber formatted-message JSON arrays (`media_type == 7`) and stripping
/// inline formatting markers (`*`, `_`, `~`, ```` ``` ````).
pub fn message_preview_text(media_type: u8, body: &str, msg_info: &str) -> String {
    let trimmed_body = body.trim();
    let trimmed_info = msg_info.trim();
    let looks_like_fmt_json = |s: &str| {
        s.starts_with('[') && (s.contains("\"Type\"") || s.contains("\"type\""))
    };

    if media_type == 7 || looks_like_fmt_json(trimmed_body) || looks_like_fmt_json(trimmed_info) {
        for candidate in [trimmed_info, trimmed_body] {
            if candidate.starts_with('[') {
                if let Ok(serde_json::Value::Array(items)) = serde_json::from_str(candidate) {
                    for item in &items {
                        let t = item
                            .get("Type")
                            .or_else(|| item.get("type"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if t.eq_ignore_ascii_case("txt") {
                            let txt = item
                                .get("Text")
                                .or_else(|| item.get("text"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim();
                            if !txt.is_empty() && !txt.starts_with('#') {
                                return clean_preview_line(txt);
                            }
                        }
                    }
                    // Fallback: carousel item text or button caption
                    for item in &items {
                        let t = item
                            .get("Type")
                            .or_else(|| item.get("type"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if t.eq_ignore_ascii_case("carousel") {
                            if let Some(arr) = item.get("items").and_then(|v| v.as_array()) {
                                for card in arr {
                                    if let Some(ct) = card.get("text").and_then(|v| v.as_str()) {
                                        let ct = ct.trim();
                                        if !ct.is_empty() && !ct.starts_with('#') {
                                            return clean_preview_line(ct);
                                        }
                                    }
                                }
                            }
                        } else if t.eq_ignore_ascii_case("btn") {
                            if let Some(cap) = item
                                .get("Caption")
                                .or_else(|| item.get("Text"))
                                .and_then(|v| v.as_str())
                            {
                                let cap = cap.trim();
                                if !cap.is_empty() && !cap.starts_with('#') {
                                    return clean_preview_line(cap);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if !trimmed_body.is_empty() && !looks_like_fmt_json(trimmed_body) {
        return clean_preview_line(trimmed_body);
    }
    media_preview_label(media_type).to_string()
}

fn clean_preview_line(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(160));
    let mut prev_space = true;
    for ch in raw.chars() {
        let mapped = match ch {
            '\n' | '\r' | '\t' => ' ',
            '*' | '~' | '`' => continue,
            _ => ch,
        };
        if mapped == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
        if out.len() >= 180 {
            break;
        }
    }
    out.trim().to_string()
}

/// Official Viber `MediaType` enum (`0..14`) verified in `Viber.exe` 29.9.2 (`0x140285080`).
pub fn media_preview_label(media_type: u8) -> &'static str {
    match media_type {
        1 => "[Photo]",
        2 => "[Voice message]",
        3 => "[Video]",
        4 => "[Sticker]",
        5 => "[Location]",
        6 => "[GIF]",
        7 => "[Formatted message]",
        8 => "[URL]",
        9 => "[Contact]",
        10 => "[File]",
        11 => "[Secret media]",
        12 => "[Business message]",
        13 => "[Viber Pay]",
        14 => "[Video note]",
        _ => "[Attachment]",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_message_actions_and_global_search() {
        let dir = std::env::temp_dir().join(format!("vitter_storage_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Storage::open(&dir.join("test.db")).unwrap();

        db.upsert_chat(&ChatRecord {
            id: "peer:+375291112233".into(),
            peer_number: "+375291112233".into(),
            name: "Alice".into(),
            ..Default::default()
        })
        .unwrap();

        db.upsert_message(&MessageRecord {
            token: 1001,
            chat_id: "peer:+375291112233".into(),
            sender_id: "+375291112233".into(),
            sender_name: "Alice".into(),
            body: "Buy milk".into(),
            timestamp: 1_700_000_001_000,
            is_outgoing: true,
            status: 1,
            ..Default::default()
        })
        .unwrap();

        db.upsert_message(&MessageRecord {
            token: 1002,
            chat_id: "peer:+375291112233".into(),
            sender_id: "+375291112233".into(),
            sender_name: "Alice".into(),
            body: "Lunch poll".into(),
            media_type: 7,
            msg_info: r#"{"poll":{"question":"Lunch?","options":[{"text":"Pizza","votes":0},{"text":"Sushi","votes":0}]}}"#.into(),
            timestamp: 1_700_000_002_000,
            is_outgoing: true,
            status: 1,
            ..Default::default()
        })
        .unwrap();

        // Edit, Reaction, Pin, Note check, Poll vote
        db.edit_message(1001, "Buy oat milk").unwrap();
        db.toggle_message_reaction(1001, "👍", "You").unwrap();
        db.set_message_pinned("peer:+375291112233", 1001, true).unwrap();
        db.toggle_note_checked(1001).unwrap();
        db.vote_poll(1002, 1, "You").unwrap();

        let m1 = db.get_message_by_token(1001).unwrap();
        assert_eq!(m1.body, "Buy oat milk");
        assert!(m1.is_edited);
        assert!(m1.is_pinned);
        assert!(m1.note_checked);
        assert!(m1.reactions.contains("👍"));

        let m2 = db.get_message_by_token(1002).unwrap();
        assert!(m2.msg_info.contains("\"votes\":1"));

        // Global search
        let hits = db.search_all_messages("oat milk", 20).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].token, 1001);

        // Seen & Archive & Delete
        db.mark_chat_messages_seen("peer:+375291112233", 1002).unwrap();
        assert_eq!(db.get_message_by_token(1002).unwrap().status, 3);
        db.set_chat_archived("peer:+375291112233", true).unwrap();
        assert!(db.list_chats().unwrap()[0].is_archived);
        db.delete_message(1002).unwrap();
        assert!(db.get_message_by_token(1002).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn contact_name_preservation_dedup_and_db_repair() {
        let dir = std::env::temp_dir().join(format!(
            "vitter_storage_repair_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Storage::open(&dir.join("test.db")).unwrap();

        // 1. Authoritative phonebook saves "Мама"
        db.upsert_phonebook_contact(&ContactRecord {
            id: "+375291234567".into(),
            phone_number: "+375291234567".into(),
            member_id: "AbCdEf12345=".into(),
            name: "Мама".into(),
            avatar_download_id: "av1".into(),
            ..Default::default()
        })
        .unwrap();

        // 2. Non-authoritative packet (e.g. OP 306 / OP 413) arrives with phone or alias -> must NOT overwrite "Мама"
        db.upsert_contact(&ContactRecord {
            id: "AbCdEf12345=".into(),
            phone_number: "+375291234567".into(),
            member_id: "AbCdEf12345=".into(),
            name: "+375291234567".into(),
            avatar_download_id: "av2".into(),
            ..Default::default()
        })
        .unwrap();
        db.upsert_contact(&ContactRecord {
            id: "AbCdEf12345=".into(),
            phone_number: "AbCdEf12345=".into(),
            member_id: "AbCdEf12345=".into(),
            name: "PublicAlias".into(),
            ..Default::default()
        })
        .unwrap();

        let contacts = db.list_contacts().unwrap();
        assert_eq!(contacts.len(), 1, "must merge into single contact row");
        assert_eq!(contacts[0].name, "Мама");
        assert_eq!(contacts[0].phone_number, "+375291234567");
        assert_eq!(contacts[0].member_id, "AbCdEf12345=");
        assert_eq!(contacts[0].avatar_download_id, "av2");

        // 3. resolve_display_name must prefer "Мама" even if wire fallback is a phone number or MID
        assert_eq!(
            db.resolve_display_name("+375291234567", "+375291234567"),
            "Мама"
        );
        assert_eq!(db.resolve_display_name("AbCdEf12345=", "AbCdEf12345="), "Мама");

        // 4. upsert_chat must not overwrite "Мама" with a phone number
        db.upsert_chat(&ChatRecord {
            id: "peer:+375291234567".into(),
            peer_number: "+375291234567".into(),
            name: "+375291234567".into(),
            last_message_time: 1000,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(db.list_chats().unwrap()[0].name, "Мама");

        // 5. upsert_message_with_options returns true on insert, false on duplicate token (no double unread!)
        let first = db
            .upsert_message_with_options(
                &MessageRecord {
                    token: 5555,
                    chat_id: "peer:+375291234567".into(),
                    sender_id: "+375291234567".into(),
                    sender_name: "+375291234567".into(),
                    body: "Привет".into(),
                    timestamp: 2000,
                    is_outgoing: false,
                    status: 2,
                    ..Default::default()
                },
                true,
            )
            .unwrap();
        let second = db
            .upsert_message_with_options(
                &MessageRecord {
                    token: 5555,
                    chat_id: "peer:+375291234567".into(),
                    sender_id: "+375291234567".into(),
                    sender_name: "+375291234567".into(),
                    body: "Привет".into(),
                    timestamp: 2000,
                    is_outgoing: false,
                    status: 2,
                    ..Default::default()
                },
                true,
            )
            .unwrap();
        assert!(first);
        assert!(!second);
        assert_eq!(db.list_chats().unwrap()[0].unread_count, 1);
        assert_eq!(db.get_message_by_token(5555).unwrap().sender_name, "Мама");

        // 6. Simulate corrupted legacy DB: cross-duplicate contacts, MID in phone_number, duplicate chats, phantom chat
        db.conn
            .execute_batch(
                r#"
                INSERT INTO contacts (id, phone_number, member_id, name, avatar_download_id)
                VALUES ('ZxYwVu98765=', 'ZxYwVu98765=', '', '+375299998877', '');
                INSERT INTO contacts (id, phone_number, member_id, name, avatar_download_id)
                VALUES ('+375299998877', '+375299998877', 'ZxYwVu98765=', 'Папа', 'av_papa');
                INSERT INTO chats (id, is_group, group_id, peer_number, name, last_message_text, last_message_sender, last_message_time, chat_type)
                VALUES ('peer:ZxYwVu98765=', 0, 0, 'ZxYwVu98765=', '+375299998877', 'Old', '+375299998877', 100, 0);
                INSERT INTO chats (id, is_group, group_id, peer_number, name, last_message_text, last_message_sender, last_message_time, chat_type)
                VALUES ('peer:+375299998877', 0, 0, '+375299998877', '+375299998877', 'New', '+375299998877', 200, 0);
                INSERT INTO chats (id, is_group, group_id, peer_number, name, last_message_text, last_message_sender, last_message_time, chat_type)
                VALUES ('peer:+375290000000', 0, 0, '+375290000000', 'Phantom', '', '', 0, 0);
                INSERT INTO messages (token, chat_id, sender_id, sender_name, body, timestamp, is_outgoing)
                VALUES (7771, 'peer:ZxYwVu98765=', '+375299998877', '+375299998877', 'Old', 100, 0);
                INSERT INTO messages (token, chat_id, sender_id, sender_name, body, timestamp, is_outgoing)
                VALUES (7772, 'peer:+375299998877', '+375299998877', '+375299998877', 'New', 200, 0);
                "#,
            )
            .unwrap();

        db.repair_contacts_and_chat_names().unwrap();

        let all_c = db.list_contacts().unwrap();
        assert_eq!(all_c.len(), 2, "cross-duplicate contacts must be merged");
        let papa = all_c.iter().find(|c| c.name == "Папа").expect("Папа preserved");
        assert_eq!(papa.phone_number, "+375299998877");
        assert_eq!(papa.member_id, "ZxYwVu98765=");

        let chats = db.list_chats().unwrap();
        assert_eq!(chats.len(), 2, "phantom chat deleted and duplicate chats merged");
        let papa_chat = chats.iter().find(|c| c.name == "Папа").expect("Папа chat repaired");
        assert_eq!(papa_chat.last_message_sender, "Папа");
        let msgs = db.list_messages(&papa_chat.id, 10, None).unwrap();
        assert_eq!(msgs.len(), 2, "messages from duplicate chat moved into surviving chat");
        assert!(msgs.iter().all(|m| m.sender_name == "Папа"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn morphe_keep_deleted_and_edit_history_preserve_content() {
        let dir = std::env::temp_dir().join(format!(
            "vitter_test_morphe_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = Storage::open(&dir.join("test.db")).unwrap();

        db.upsert_chat(&ChatRecord {
            id: "peer:+375291112233".into(),
            peer_number: "+375291112233".into(),
            name: "Тест".into(),
            ..Default::default()
        })
        .unwrap();

        db.upsert_message_with_options(
            &MessageRecord {
                token: 9001,
                chat_id: "peer:+375291112233".into(),
                sender_id: "+375291112233".into(),
                sender_name: "Тест".into(),
                body: "Версия 1".into(),
                timestamp: 1000,
                ..Default::default()
            },
            false,
        )
        .unwrap();

        // Local edit appends previous version to edit_history
        db.edit_message(9001, "Версия 2").unwrap();
        let after_edit = db.get_message_by_token(9001).unwrap();
        assert_eq!(after_edit.body, "Версия 2");
        assert!(after_edit.is_edited);
        let hist: Vec<serde_json::Value> = serde_json::from_str(&after_edit.edit_history).unwrap();
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0]["body"], "Версия 1");

        // Incoming redelivered edit also appends previous version
        db.upsert_message_with_options(
            &MessageRecord {
                token: 9001,
                chat_id: "peer:+375291112233".into(),
                sender_id: "+375291112233".into(),
                sender_name: "Тест".into(),
                body: "Версия 3".into(),
                timestamp: 1000,
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let after_remote_edit = db.get_message_by_token(9001).unwrap();
        assert_eq!(after_remote_edit.body, "Версия 3");
        let hist2: Vec<serde_json::Value> =
            serde_json::from_str(&after_remote_edit.edit_history).unwrap();
        assert_eq!(hist2.len(), 2);
        assert_eq!(hist2[1]["body"], "Версия 2");

        // Remote deletion keeps message text & history, sets is_deleted_remotely
        let cid = db.mark_message_deleted_remotely(9001).unwrap();
        assert_eq!(cid.as_deref(), Some("peer:+375291112233"));
        let kept = db.get_message_by_token(9001).unwrap();
        assert!(kept.is_deleted_remotely);
        assert_eq!(kept.body, "Версия 3");
        assert!(!kept.edit_history.is_empty());

        // Meta bool helper persists preferences
        assert!(db.get_meta_bool("morphe_keep_deleted", true));
        db.set_meta_bool("morphe_keep_deleted", false).unwrap();
        assert!(!db.get_meta_bool("morphe_keep_deleted", true));

        // Account device_key_hex is encrypted at rest and transparently migrated from legacy plaintext
        let secret_key = "0123456789abcdef".repeat(4);
        db.save_account(&AccountState {
            udid_hex: "aa".repeat(20),
            device_key_hex: secret_key.clone(),
            phone_number: "+375291112233".into(),
            activated: true,
            ..Default::default()
        })
        .unwrap();
        let raw_db_key: String = db
            .conn
            .query_row("SELECT device_key_hex FROM account WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert!(raw_db_key.starts_with(keystore::STRING_PREFIX));
        assert!(!raw_db_key.contains(&secret_key));
        assert_eq!(db.load_account().unwrap().unwrap().device_key_hex, secret_key);

        // Simulate legacy plaintext row -> load_account returns it and migrates row in-place
        db.conn
            .execute(
                "UPDATE account SET device_key_hex = ?1 WHERE id = 1",
                params![secret_key],
            )
            .unwrap();
        assert_eq!(db.load_account().unwrap().unwrap().device_key_hex, secret_key);
        let migrated_raw: String = db
            .conn
            .query_row("SELECT device_key_hex FROM account WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert!(migrated_raw.starts_with(keystore::STRING_PREFIX));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_encryption_migration_and_search_work_transparently() {
        let dir = std::env::temp_dir().join(format!(
            "vitter_test_enc_hist_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db_path = dir.join("vitter.db");
        let db = Storage::open(&db_path).unwrap();

        db.upsert_chat(&ChatRecord {
            id: "peer:+375291110000".into(),
            peer_number: "+375291110000".into(),
            name: "Алиса".into(),
            last_message_text: "Секретное превью".into(),
            last_message_time: 1000,
            ..Default::default()
        })
        .unwrap();

        db.upsert_message_with_options(
            &MessageRecord {
                token: 42001,
                chat_id: "peer:+375291110000".into(),
                sender_id: "+375291110000".into(),
                sender_name: "Алиса".into(),
                body: "Встречаемся в Минске https://example.org/map".into(),
                media_type: 0,
                download_id: "dl_enc_test".into(),
                enc_params_hex: "deadbeef".into(),
                msg_info: r#"{"Title":"Карта"}"#.into(),
                timestamp: 2000,
                ..Default::default()
            },
            false,
        )
        .unwrap();
        db.toggle_message_reaction(42001, "👍", "me").unwrap();
        db.edit_message(42001, "Встречаемся в Гродно https://example.org/map2")
            .unwrap();

        // Raw SQLite values must all be encrypted (enc:v1:...) with zero plaintext leaks.
        let (raw_body, raw_info, raw_enc, raw_react, raw_hist): (
            String,
            String,
            String,
            String,
            String,
        ) = db
            .conn
            .query_row(
                "SELECT body, msg_info, enc_params_hex, reactions, edit_history FROM messages WHERE token = 42001",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                },
            )
            .unwrap();
        for raw in [&raw_body, &raw_info, &raw_enc, &raw_react, &raw_hist] {
            assert!(raw.starts_with(keystore::STRING_PREFIX));
        }
        assert!(!raw_body.contains("Гродно"));
        assert!(!raw_info.contains("Карта"));
        assert!(!raw_hist.contains("Минске"));

        let raw_preview: String = db
            .conn
            .query_row(
                "SELECT last_message_text FROM chats WHERE id = 'peer:+375291110000'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(raw_preview.starts_with(keystore::STRING_PREFIX));
        assert!(!raw_preview.contains("Гродно"));

        // Decrypted read, Unicode case-insensitive search, link listing, and media meta work seamlessly.
        let found_chat = db.search_messages("peer:+375291110000", "гродно", 10).unwrap();
        assert_eq!(found_chat.len(), 1);
        assert_eq!(found_chat[0].token, 42001);

        let found_all = db.search_all_messages("карта", 10).unwrap();
        assert_eq!(found_all.len(), 1);

        let links = db.list_chat_media("peer:+375291110000", "links", 10).unwrap();
        assert_eq!(links.len(), 1);

        let meta = db.get_message_media_meta("dl_enc_test").unwrap();
        assert_eq!(meta.1, "deadbeef");

        // Simulate legacy unencrypted DB before migration flag and reopen -> auto-migrates in place.
        db.conn
            .execute_batch(
                r#"
                DELETE FROM meta WHERE key = 'history_encryption_v1';
                INSERT INTO messages (token, chat_id, sender_id, sender_name, body, msg_info, timestamp)
                VALUES (42002, 'peer:+375291110000', '+375291110000', 'Алиса', 'Legacy plain text', '{"k":"v"}', 3000);
                "#,
            )
            .unwrap();
        drop(db);

        let reopened = Storage::open(&db_path).unwrap();
        let migrated_raw_body: String = reopened
            .conn
            .query_row("SELECT body FROM messages WHERE token = 42002", [], |r| r.get(0))
            .unwrap();
        assert!(migrated_raw_body.starts_with(keystore::STRING_PREFIX));
        assert!(!migrated_raw_body.contains("Legacy"));
        assert_eq!(
            reopened.get_message_by_token(42002).unwrap().body,
            "Legacy plain text"
        );

        // Tampered ciphertext must return an error instead of leaking gibberish.
        reopened
            .conn
            .execute(
                "UPDATE messages SET body = 'enc:v1:AAAA' WHERE token = 42002",
                [],
            )
            .unwrap();
        assert!(reopened.list_messages("peer:+375291110000", 10, None).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn business_external_ids_never_collide_with_personal_contacts_and_repair_corrupted_rows() {
        let dir = std::env::temp_dir().join(format!(
            "vitter_test_biz_isolation_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db_path = dir.join("vitter.db");
        let db = Storage::open(&db_path).unwrap();

        // 1. Insert a personal group contact with empty phone_number (MID-only, like Yana)
        db.upsert_contact(&ContactRecord {
            id: "0kHygw8jAGGXkyQA9u5LLvIiZqA=".into(),
            phone_number: String::new(),
            member_id: "0kHygw8jAGGXkyQA9u5LLvIiZqA=".into(),
            name: "Yana".into(),
            avatar_download_id: "0-03-05-aaa".into(),
            ..Default::default()
        })
        .unwrap();

        // 2. Upserting a business contact (`External:13433`) MUST NOT merge into Yana!
        db.upsert_contact(&ContactRecord {
            id: "External:13433".into(),
            phone_number: "External:13433".into(),
            member_id: String::new(),
            name: "GREEN".into(),
            ..Default::default()
        })
        .unwrap();

        let contacts = db.list_contacts().unwrap();
        let yana = contacts
            .iter()
            .find(|c| c.id == "0kHygw8jAGGXkyQA9u5LLvIiZqA=")
            .expect("Yana preserved");
        assert!(yana.phone_number.is_empty(), "Yana must not inherit External:13433");
        assert_eq!(yana.name, "Yana");
        let green = contacts
            .iter()
            .find(|c| c.id == "External:13433")
            .expect("GREEN stored separately");
        assert_eq!(green.name, "GREEN");

        // 3. Formatted message preview extracts clean text from msg_info and skips `#txt` template
        let preview = message_preview_text(
            7,
            r##"[{"Type":"txt","Text":"#txt","Size":1}]"##,
            r#"[{"Type":"txt","Text":"*Скидки в ГИППО!*\n_Только сегодня_","Size":1}]"#,
        );
        assert_eq!(preview, "Скидки в ГИППО! _Только сегодня_");

        // 4. Simulate pre-fix corrupted DB (Yana bound to External:4733 + 0-03 avatar on business chat)
        db.conn
            .execute_batch(
                r#"
                DELETE FROM meta WHERE key = 'fix_corrupted_business_contacts_v1';
                INSERT INTO contacts (id, phone_number, member_id, name, avatar_download_id)
                VALUES ('/8eKXfzFswNuzTG7lApJHkHVb+M=', 'External:4733', '/8eKXfzFswNuzTG7lApJHkHVb+M=', 'Luba', '0-03-05-bbb');
                INSERT INTO chats (id, is_group, group_id, peer_number, name, avatar_download_id, avatar_local_path, chat_type)
                VALUES ('peer:External:4733', 0, 0, 'External:4733', 'Luba', '0-03-05-bbb', '/tmp/0-03-05-bbb.jpg', 3);
                "#,
            )
            .unwrap();
        drop(db);

        let reopened = Storage::open(&db_path).unwrap();
        let luba = reopened
            .list_contacts()
            .unwrap()
            .into_iter()
            .find(|c| c.id == "/8eKXfzFswNuzTG7lApJHkHVb+M=")
            .expect("Luba kept as personal contact");
        assert!(luba.phone_number.is_empty());
        assert_eq!(luba.name, "Luba");

        let gippo_chat = reopened
            .list_chats()
            .unwrap()
            .into_iter()
            .find(|c| c.id == "peer:External:4733")
            .expect("External:4733 chat kept");
        assert_eq!(gippo_chat.name, "External:4733");
        assert!(gippo_chat.avatar_local_path.is_empty());
        assert!(gippo_chat.avatar_download_id.is_empty());

        // 5. Applying resolved business metadata updates name cleanly
        assert!(reopened
            .apply_business_app_metadata(4733, "ГИППО", "")
            .unwrap());
        let gippo_after = reopened
            .list_chats()
            .unwrap()
            .into_iter()
            .find(|c| c.id == "peer:External:4733")
            .unwrap();
        assert_eq!(gippo_after.name, "ГИППО");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
