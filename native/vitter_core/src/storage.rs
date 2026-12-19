//! Cross-platform local SQLite storage (`vitter.db`) for account credentials,
//! contacts, chats, group participants, and message history.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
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
}

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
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
        let storage = Self { conn };
        let _ = storage.backfill_chat_types();
        let _ = storage.run_one_time_data_fixes();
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
        Ok(storage)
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
        Ok(())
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
                "SELECT udid_hex, device_key_hex, phone_number, member_id, encrypted_member_id, display_name, activated FROM account WHERE id = 1",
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
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn save_account(&self, acc: &AccountState) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO account (id, udid_hex, device_key_hex, phone_number, member_id, encrypted_member_id, display_name, activated)
            VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(id) DO UPDATE SET
                udid_hex = excluded.udid_hex,
                device_key_hex = excluded.device_key_hex,
                phone_number = excluded.phone_number,
                member_id = excluded.member_id,
                encrypted_member_id = excluded.encrypted_member_id,
                display_name = excluded.display_name,
                activated = excluded.activated
            "#,
            params![
                acc.udid_hex,
                acc.device_key_hex,
                acc.phone_number,
                acc.member_id,
                acc.encrypted_member_id,
                acc.display_name,
                if acc.activated { 1 } else { 0 },
            ],
        )?;
        Ok(())
    }

    pub fn clear_account(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "DELETE FROM account; DELETE FROM messages; DELETE FROM participants; DELETE FROM chats; DELETE FROM contacts;",
        )?;
        Ok(())
    }

    pub fn upsert_contact(&self, c: &ContactRecord) -> Result<(), StorageError> {
        let key = if !c.id.is_empty() {
            c.id.clone()
        } else if !c.member_id.is_empty() {
            c.member_id.clone()
        } else {
            c.phone_number.clone()
        };
        if key.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            r#"
            INSERT INTO contacts (id, phone_number, member_id, name, avatar_download_id)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(id) DO UPDATE SET
                phone_number = CASE WHEN excluded.phone_number != '' THEN excluded.phone_number ELSE contacts.phone_number END,
                member_id = CASE WHEN excluded.member_id != '' THEN excluded.member_id ELSE contacts.member_id END,
                name = CASE WHEN excluded.name != '' THEN excluded.name ELSE contacts.name END,
                avatar_download_id = CASE WHEN excluded.avatar_download_id != '' THEN excluded.avatar_download_id ELSE contacts.avatar_download_id END
            "#,
            params![key, c.phone_number, c.member_id, c.name, c.avatar_download_id],
        )?;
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

    /// Resolves a human-readable display name from contacts or participants (never returns empty if any identifier exists).
    pub fn resolve_display_name(&self, identifier: &str, fallback_name: &str) -> String {
        if !fallback_name.trim().is_empty() {
            return fallback_name.trim().to_string();
        }
        if identifier.is_empty() {
            return String::new();
        }
        let clean = identifier.trim_start_matches('+');
        if let Ok(Some(name)) = self
            .conn
            .query_row(
                "SELECT name FROM contacts WHERE (id = ?1 OR phone_number = ?1 OR member_id = ?1 OR LTRIM(phone_number, '+') = ?2 OR LTRIM(id, '+') = ?2) AND name != '' LIMIT 1",
                params![identifier, clean],
                |r| r.get::<_, String>(0),
            )
            .optional()
        {
            return name;
        }
        if let Ok(Some(name)) = self
            .conn
            .query_row(
                "SELECT name FROM participants WHERE (member_id = ?1 OR phone_number = ?1 OR LTRIM(phone_number, '+') = ?2) AND name != '' LIMIT 1",
                params![identifier, clean],
                |r| r.get::<_, String>(0),
            )
            .optional()
        {
            return name;
        }
        identifier.to_string()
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
        self.conn.execute(
            r#"
            INSERT INTO chats (
                id, is_group, group_id, peer_number, name, avatar_download_id, avatar_local_path,
                last_message_text, last_message_sender, last_message_time, unread_count, is_muted, is_pinned, member_count, chat_type
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
            ON CONFLICT(id) DO UPDATE SET
                name = CASE
                    WHEN excluded.name != ''
                     AND excluded.name != 'You'
                     AND NOT (
                         chats.name != ''
                         AND chats.name NOT LIKE 'Group #%'
                         AND chats.name NOT LIKE 'Community #%'
                         AND (excluded.name LIKE 'Group #%' OR excluded.name LIKE 'Community #%')
                     )
                    THEN excluded.name
                    ELSE chats.name
                END,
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
                chat.name,
                chat.avatar_download_id,
                chat.avatar_local_path,
                chat.last_message_text,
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

    pub fn upsert_message(&self, m: &MessageRecord) -> Result<(), StorageError> {
        self.upsert_message_with_options(m, true)
    }

    pub fn upsert_message_with_options(
        &self,
        m: &MessageRecord,
        increment_unread: bool,
    ) -> Result<(), StorageError> {
        let resolved_sender = self.resolve_display_name(&m.sender_id, &m.sender_name);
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
                    WHEN messages.body IN (
                        '[Photo]', '[Video]', '[Voice message]', '[File]', '[Sticker]',
                        '[Location]', '[GIF]', '[Formatted message]', '[URL]', '[Contact]',
                        '[Secret media]', '[Business message]', '[Viber Pay]', '[Video note]',
                        '[Attachment]', '[Media]'
                    ) THEN ''
                    ELSE messages.body
                END,
                sender_name = CASE WHEN excluded.sender_name != '' THEN excluded.sender_name ELSE messages.sender_name END,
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
                m.body,
                m.media_type as i64,
                m.download_id,
                m.bucket,
                m.local_path,
                m.timestamp,
                if m.is_outgoing { 1 } else { 0 },
                m.status as i64,
                m.thumb_path,
                m.enc_params_hex,
                m.msg_info,
                m.lat as i64,
                m.lon as i64,
                m.duration as i64,
            ],
        )?;

        // Keep chat's last_message_text / last_message_time fresh automatically!
        let preview = if !m.body.is_empty() {
            m.body.clone()
        } else {
            media_preview_label(m.media_type).to_string()
        };
        let unread_delta = if increment_unread && !m.is_outgoing {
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
                preview,
                resolved_sender,
                m.timestamp,
                unread_delta,
            ],
        )?;
        Ok(())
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
        self.conn
            .query_row(
                "SELECT media_type, enc_params_hex FROM messages WHERE download_id = ?1 LIMIT 1",
                params![download_id],
                |r| Ok((r.get::<_, i64>(0)? as u8, r.get::<_, String>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_message_media_meta_ex(&self, download_id: &str) -> Option<(u8, String, u8)> {
        self.conn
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
            .flatten()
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
            out.push(row?);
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
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked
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
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked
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
                out.push(row?);
            }
        } else {
            let rows = stmt.query_map(params![chat_id, limit], Self::map_message_row)?;
            for row in rows {
                out.push(row?);
            }
        }
        // Return chronological order (oldest -> newest) for chat view
        out.reverse();
        Ok(out)
    }

    /// Queries shared media (`"media"`), files (`"files"`), or links (`"links"`) for the Chat Info / Profile panel.
    pub fn list_chat_media(
        &self,
        chat_id: &str,
        kind: &str,
        limit: i64,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let filter_sql = match kind {
            "files" => "m.media_type = 10",
            "links" => "(m.media_type = 8 OR m.body LIKE '%http://%' OR m.body LIKE '%https://%')",
            _ => "m.media_type IN (1, 3, 6, 11, 14)",
        };
        let sql = format!(
            r#"
            SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                   m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                   m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                   m.msg_info, m.lat, m.lon, m.duration,
                   m.is_edited, m.is_pinned, m.reactions, m.note_checked
            FROM messages m
            WHERE m.chat_id = ?1 AND {filter_sql}
            ORDER BY m.timestamp DESC, m.token DESC
            LIMIT ?2
            "#
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![chat_id, limit.clamp(1, 200)], Self::map_message_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Searches messages within a single chat (case-insensitive substring match on body/msg_info).
    pub fn search_messages(
        &self,
        chat_id: &str,
        query: &str,
        limit: i64,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let like = format!("%{q}%");
        let mut stmt = self.conn.prepare(
            r#"
            SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                   m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                   m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                   m.msg_info, m.lat, m.lon, m.duration,
                   m.is_edited, m.is_pinned, m.reactions, m.note_checked
            FROM messages m
            WHERE m.chat_id = ?1 AND (m.body LIKE ?2 OR m.msg_info LIKE ?2)
            ORDER BY m.timestamp DESC, m.token DESC
            LIMIT ?3
            "#,
        )?;
        let rows = stmt.query_map(params![chat_id, like, limit.clamp(1, 200)], Self::map_message_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out.reverse();
        Ok(out)
    }

    /// Searches messages across ALL chats.
    pub fn search_all_messages(
        &self,
        query: &str,
        limit: i64,
    ) -> Result<Vec<MessageRecord>, StorageError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let like = format!("%{q}%");
        let mut stmt = self.conn.prepare(
            r#"
            SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                   m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                   m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                   m.msg_info, m.lat, m.lon, m.duration,
                   m.is_edited, m.is_pinned, m.reactions, m.note_checked
            FROM messages m
            WHERE m.body LIKE ?1 OR m.msg_info LIKE ?1
            ORDER BY m.timestamp DESC, m.token DESC
            LIMIT ?2
            "#,
        )?;
        let rows = stmt.query_map(params![like, limit.clamp(1, 200)], Self::map_message_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_message_by_token(&self, token: u64) -> Option<MessageRecord> {
        self.conn
            .query_row(
                r#"
                SELECT m.token, m.seq, m.chat_id, m.sender_id, m.sender_name,
                       m.body, m.media_type, m.download_id, m.bucket, m.local_path,
                       m.timestamp, m.is_outgoing, m.status, m.thumb_path, m.enc_params_hex,
                       m.msg_info, m.lat, m.lon, m.duration,
                       m.is_edited, m.is_pinned, m.reactions, m.note_checked
                FROM messages m
                WHERE m.token = ?1
                LIMIT 1
                "#,
                params![token as i64],
                Self::map_message_row,
            )
            .optional()
            .ok()
            .flatten()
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
                "SELECT body, media_type, sender_name, timestamp FROM messages WHERE chat_id = ?1 ORDER BY timestamp DESC, token DESC LIMIT 1",
                params![chat_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)? as u8,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;
        if let Some((body, mt, sender, ts)) = latest {
            let preview = if !body.is_empty() {
                body
            } else {
                media_preview_label(mt).to_string()
            };
            self.conn.execute(
                "UPDATE chats SET last_message_text = ?2, last_message_sender = ?3, last_message_time = ?4 WHERE id = ?1",
                params![chat_id, preview, sender, ts],
            )?;
        } else {
            self.conn.execute(
                "UPDATE chats SET last_message_text = '', last_message_sender = '', last_message_time = 0 WHERE id = ?1",
                params![chat_id],
            )?;
        }
        Ok(())
    }

    pub fn edit_message(&self, token: u64, new_body: &str) -> Result<Option<String>, StorageError> {
        let chat_id = self.find_chat_id_by_message_token(token);
        if let Some(ref cid) = chat_id {
            self.conn.execute(
                "UPDATE messages SET body = ?2, is_edited = 1 WHERE token = ?1",
                params![token as i64, new_body],
            )?;
            let _ = self.refresh_chat_last_message(cid);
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
        self.conn.execute(
            "UPDATE messages SET reactions = ?2 WHERE token = ?1",
            params![token as i64, json],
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
        self.conn.execute(
            "UPDATE messages SET msg_info = ?2 WHERE token = ?1",
            params![token as i64, updated],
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
}
