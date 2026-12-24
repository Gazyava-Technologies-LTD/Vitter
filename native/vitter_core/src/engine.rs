//! Autonomous async Viber protocol engine (`VitterEngine`).
//!
//! Runs completely standalone on Tokio with ZERO dependency on `Viber.exe`.
//! Handles SN handshake, QR secondary activation, KeepAlive, contacts/groups recovery,
//! participant resolution, real-time messaging, typing indicators, and media downloads.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use base64::Engine as _;
use serde::Serialize;
use thiserror::Error;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

use crate::crypto::{
    decode_device_key_hex, decode_udid_hex, generate_udid, QrKeyPair, SecureChannel,
    PREREG_USER_KEY,
};
use crate::e2ee::{
    decrypt_secret_sync_291, decrypt_viber_file, decrypt_viber_file_legacy_zero_tag,
    parse_download_ep, E2eeState,
};
use crate::history_import::import_history_zip_with_progress;
use crate::messages::*;
use crate::storage::{
    AccountState, ChatRecord, ContactRecord, MessageRecord, ParticipantRecord, Storage,
};
use crate::transport::{SnConnection, TransportError, DEFAULT_SN_HOST, DEFAULT_SN_PORT};
use crate::web_api::{WebApiClient, WebApiError, PROTOCOL_VERSION};

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("transport error: {0}")]
    Transport(#[from] TransportError),
    #[error("web api error: {0}")]
    WebApi(#[from] WebApiError),
    #[error("storage error: {0}")]
    Storage(#[from] crate::storage::StorageError),
    #[error("crypto error: {0}")]
    Crypto(#[from] crate::crypto::CryptoError),
    #[error("protocol error: {0}")]
    Protocol(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CoreEvent {
    StateChanged {
        state: String,
        phone_number: String,
        member_id: String,
        display_name: String,
        error: String,
    },
    QrReady {
        qr_uri: String,
        udid_hex: String,
        ttl_seconds: i32,
    },
    SyncProgress {
        stage: String,
        percent: u8,
    },
    ChatsUpdated,
    MessagesUpdated {
        chat_id: String,
    },
    ParticipantsUpdated {
        chat_id: String,
    },
    Typing {
        chat_id: String,
        sender: String,
        active: bool,
    },
    MediaDownloaded {
        download_id: String,
        local_path: String,
    },
    MediaDownloadFailed {
        download_id: String,
    },
    LastOnlineUpdated {
        phone: String,
        is_online: bool,
        last_online_ms: i64,
    },
    IncomingMessageNotification {
        chat_id: String,
        sender_name: String,
        preview: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug)]
enum Command {
    StartQrLogin,
    SendMessage {
        chat_id: String,
        text: String,
    },
    SendRichMessage {
        chat_id: String,
        payload_json: String,
    },
    EditMessage {
        chat_id: String,
        token: u64,
        new_text: String,
    },
    DeleteMessage {
        chat_id: String,
        token: u64,
        for_everyone: bool,
        silent: bool,
    },
    ForwardMessage {
        from_token: u64,
        target_chat_id: String,
    },
    ToggleReaction {
        token: u64,
        emoji: String,
    },
    PinMessage {
        chat_id: String,
        token: u64,
        pinned: bool,
    },
    ToggleNoteChecked {
        token: u64,
    },
    VotePoll {
        token: u64,
        option_index: usize,
    },
    SendBotAction {
        chat_id: String,
        payload_json: String,
    },
    RequestLastOnline {
        phones: Vec<String>,
    },
    SyncMutedGroups,
    CreateGroup {
        name: String,
        members: Vec<String>,
    },
    GroupAddMembers {
        group_id: u64,
        members: Vec<String>,
    },
    GroupRemoveMembers {
        group_id: u64,
        members: Vec<String>,
    },
    GroupLeave {
        group_id: u64,
    },
    GroupRename {
        group_id: u64,
        new_name: String,
    },
    SetContactBlocked {
        phone_or_id: String,
        blocked: bool,
    },
    SendTyping {
        chat_id: String,
        active: bool,
    },
    RequestGroupInfo {
        group_id: u64,
    },
    RequestUsersDetails {
        user_ids: Vec<String>,
        input_type: u8,
    },
    SyncAll,
    MarkChatRead {
        chat_id: String,
    },
    DownloadMedia {
        download_id: String,
        bucket: String,
        is_photo: bool,
    },
    SetChatArchived {
        chat_id: String,
        archived: bool,
    },
    ClearChatHistory {
        chat_id: String,
    },
    DeleteChat {
        chat_id: String,
    },
    Logout,
    Shutdown,
}

enum IncomingAction {
    ReconnectActivated([u8; 20], [u8; 32]),
    DisconnectReconnect,
    UnlinkedLogout,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub state: String,
    pub connected: bool,
    pub activated: bool,
    pub phone_number: String,
    pub member_id: String,
    pub display_name: String,
    pub avatar_download_id: String,
    pub avatar_local_path: String,
    pub qr_uri: String,
    pub last_error: String,
    pub needs_metadata_resync: bool,
}

struct SharedState {
    status: EngineStatus,
    events: Arc<Mutex<VecDeque<CoreEvent>>>,
    storage: Storage,
    db_path: PathBuf,
    media_dir: PathBuf,
    e2ee_path: PathBuf,
    e2ee: E2eeState,
    download_url: String,
    last_pg_token: u64,
    initial_backlog_done: bool,
    connected_at_ms: i64,
    last_sync_request_ts: u64,
    sync_history_in_flight: bool,
    in_flight_downloads: HashSet<String>,
    pending_306: Vec<End2EndRecvSecureMsg>,
    failed_306_counts: HashMap<u64, u8>,
    pending_312: Vec<End2EndRecvSecureGroupMsg>,
    failed_312_counts: HashMap<u64, u8>,
}

impl SharedState {
    fn advance_pg_token(&mut self, token: u64) {
        if token > self.last_pg_token {
            self.last_pg_token = token;
            let _ = self.storage.set_meta_u64("last_pg_token", token);
        }
    }

    /// Refreshes the user's own `display_name`, `avatar_download_id`, and `avatar_local_path`
    /// from the `contacts` table and persists any newly discovered profile fields into `account`.
    fn refresh_self_profile_from_storage(&mut self) -> bool {
        let Some((cname, av_dl, av_local)) = self
            .storage
            .lookup_self_profile(&self.status.phone_number, &self.status.member_id)
        else {
            return false;
        };
        let mut changed = false;
        if !crate::storage::is_low_quality_name(&cname)
            && (crate::storage::is_low_quality_name(&self.status.display_name)
                || self.status.display_name == self.status.phone_number)
        {
            self.status.display_name = cname;
            changed = true;
        }
        if !av_dl.is_empty() && self.status.avatar_download_id != av_dl {
            self.status.avatar_download_id = av_dl;
            changed = true;
        }
        if !av_local.is_empty() && self.status.avatar_local_path != av_local {
            self.status.avatar_local_path = av_local;
            changed = true;
        }
        if changed {
            if let Ok(Some(mut acc)) = self.storage.load_account() {
                acc.display_name = self.status.display_name.clone();
                acc.avatar_download_id = self.status.avatar_download_id.clone();
                acc.avatar_local_path = self.status.avatar_local_path.clone();
                let _ = self.storage.save_account(&acc);
            }
        }
        changed
    }

    /// Suppresses desktop notifications for offline catch-up/backlog messages delivered on startup
    /// or reconnect, and for already-seen redelivered tokens.
    fn should_notify_incoming(&self, was_inserted: bool, is_outgoing: bool, msg_ts: i64) -> bool {
        if !was_inserted || is_outgoing {
            return false;
        }
        let now_ms = now_unix_millis() as i64;
        let backlog_cleared = self.initial_backlog_done
            || (self.connected_at_ms > 0 && now_ms >= self.connected_at_ms + 6_000);
        if !backlog_cleared {
            return false;
        }
        if self.connected_at_ms > 0 && msg_ts > 0 && msg_ts < self.connected_at_ms - 60_000 {
            return false;
        }
        true
    }
    fn push_event(&mut self, ev: CoreEvent) {
        let mut q = self.events.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(ev, CoreEvent::ChatsUpdated)
            && q.iter().any(|e| matches!(e, CoreEvent::ChatsUpdated))
        {
            return;
        }
        if q.len() >= 1024 {
            q.pop_front();
        }
        q.push_back(ev);
    }

    fn set_state(&mut self, state: &str, connected: bool, err: &str) {
        self.status.state = state.to_string();
        self.status.connected = connected;
        self.status.last_error = err.to_string();
        let ev = CoreEvent::StateChanged {
            state: self.status.state.clone(),
            phone_number: self.status.phone_number.clone(),
            member_id: self.status.member_id.clone(),
            display_name: self.status.display_name.clone(),
            error: self.status.last_error.clone(),
        };
        self.push_event(ev);
    }
}

static TRACE_LOG_PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

pub struct VitterEngine {
    runtime: Mutex<Option<Runtime>>,
    cmd_tx: mpsc::UnboundedSender<Command>,
    shared: Arc<Mutex<SharedState>>,
    events: Arc<Mutex<VecDeque<CoreEvent>>>,
}

impl VitterEngine {
    pub fn start(data_dir: PathBuf) -> Result<Self, EngineError> {
        let db_path = data_dir.join("vitter.db");
        let media_dir = data_dir.join("media");
        let e2ee_path = data_dir.join("e2ee_state.json");
        std::fs::create_dir_all(&media_dir).ok();
        {
            let slot = TRACE_LOG_PATH.get_or_init(|| Mutex::new(None));
            *slot.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(data_dir.join("rx_opcodes.log"));
        }
        let storage = Storage::open(&db_path)?;
        let (e2ee, e2ee_load_err) = match E2eeState::load_checked(&e2ee_path) {
            Ok(state) => (state, None),
            Err(e) => (E2eeState::default(), Some(e.to_string())),
        };
        let (mut saved_acc, account_unlock_err) = match storage.load_account() {
            Ok(opt) => (opt.unwrap_or_default(), None),
            Err(crate::storage::StorageError::Keystore(e)) => (
                AccountState::default(),
                Some(format!(
                    "Encrypted device keys could not be unlocked on this machine ({e}). Please re-link via QR code."
                )),
            ),
            Err(e) => return Err(e.into()),
        };
        if let Some((cname, av_dl, av_local)) =
            storage.lookup_self_profile(&saved_acc.phone_number, &saved_acc.member_id)
        {
            let mut acc_changed = false;
            if !crate::storage::is_low_quality_name(&cname)
                && (crate::storage::is_low_quality_name(&saved_acc.display_name)
                    || saved_acc.display_name == saved_acc.phone_number)
            {
                saved_acc.display_name = cname;
                acc_changed = true;
            }
            if !av_dl.is_empty() && saved_acc.avatar_download_id.is_empty() {
                saved_acc.avatar_download_id = av_dl;
                acc_changed = true;
            }
            if !av_local.is_empty() && saved_acc.avatar_local_path.is_empty() {
                saved_acc.avatar_local_path = av_local;
                acc_changed = true;
            }
            if acc_changed && saved_acc.activated {
                let _ = storage.save_account(&saved_acc);
            }
        }

        let startup_key_err = account_unlock_err.or_else(|| {
            e2ee_load_err.map(|e| {
                format!(
                    "Encrypted E2EE keyring could not be unlocked (backup saved: {e}). Re-link device if messages fail to decrypt."
                )
            })
        });

        let status = EngineStatus {
            state: if saved_acc.activated {
                "connecting".into()
            } else {
                "logged_out".into()
            },
            connected: false,
            activated: saved_acc.activated,
            phone_number: saved_acc.phone_number.clone(),
            member_id: saved_acc.member_id.clone(),
            display_name: saved_acc.display_name.clone(),
            avatar_download_id: saved_acc.avatar_download_id.clone(),
            avatar_local_path: saved_acc.avatar_local_path.clone(),
            qr_uri: String::new(),
            last_error: startup_key_err.clone().unwrap_or_default(),
            needs_metadata_resync: storage.needs_metadata_resync(),
        };

        let events = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(ref err_msg) = startup_key_err {
            events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(CoreEvent::Error {
                    message: err_msg.clone(),
                });
        }

        let last_pg_token = storage.get_meta_u64("last_pg_token");
        let shared = Arc::new(Mutex::new(SharedState {
            status,
            events: Arc::clone(&events),
            storage,
            db_path,
            media_dir,
            e2ee_path,
            e2ee,
            download_url: String::new(),
            last_pg_token,
            initial_backlog_done: false,
            connected_at_ms: 0,
            last_sync_request_ts: 0,
            sync_history_in_flight: false,
            in_flight_downloads: HashSet::new(),
            pending_306: Vec::new(),
            failed_306_counts: HashMap::new(),
            pending_312: Vec::new(),
            failed_312_counts: HashMap::new(),
        }));

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| EngineError::Protocol(format!("tokio init failed: {e}")))?;

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let shared_bg = Arc::clone(&shared);

        runtime.spawn(async move {
            run_engine_loop(shared_bg, cmd_rx).await;
        });

        Ok(Self {
            runtime: Mutex::new(Some(runtime)),
            cmd_tx,
            shared,
            events,
        })
    }

    pub fn poll_event(&self) -> Option<CoreEvent> {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
    }

    pub fn get_status(&self) -> EngineStatus {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .status
            .clone()
    }

    pub fn start_qr_login(&self) {
        let _ = self.cmd_tx.send(Command::StartQrLogin);
    }

    pub fn send_message(&self, chat_id: String, text: String) {
        let _ = self.cmd_tx.send(Command::SendMessage { chat_id, text });
    }

    pub fn send_typing(&self, chat_id: String, active: bool) {
        let _ = self.cmd_tx.send(Command::SendTyping { chat_id, active });
    }

    pub fn request_group_info(&self, group_id: u64) {
        let _ = self.cmd_tx.send(Command::RequestGroupInfo { group_id });
    }

    pub fn request_users_details(&self, user_ids: Vec<String>, input_type: u8) {
        let _ = self
            .cmd_tx
            .send(Command::RequestUsersDetails { user_ids, input_type });
    }

    pub fn sync_all(&self) {
        let _ = self.cmd_tx.send(Command::SyncAll);
    }

    pub fn mark_chat_read(&self, chat_id: String) {
        let _ = self.cmd_tx.send(Command::MarkChatRead { chat_id });
    }

    pub fn download_media(&self, download_id: String, bucket: String, is_photo: bool) {
        let _ = self.cmd_tx.send(Command::DownloadMedia {
            download_id,
            bucket,
            is_photo,
        });
    }

    pub fn logout(&self) {
        let _ = self.cmd_tx.send(Command::Logout);
    }

    pub fn list_chats(&self) -> Vec<ChatRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .list_chats()
            .unwrap_or_default()
    }

    pub fn list_messages(&self, chat_id: &str, limit: i64, before_ts: Option<i64>) -> Vec<MessageRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .list_messages(chat_id, limit, before_ts)
            .unwrap_or_default()
    }

    pub fn list_participants(&self, chat_id: &str) -> Vec<ParticipantRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .list_participants(chat_id)
            .unwrap_or_default()
    }

    pub fn list_contacts(&self) -> Vec<ContactRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .list_contacts()
            .unwrap_or_default()
    }

    pub fn list_chat_media(&self, chat_id: &str, kind: &str, limit: i64) -> Vec<MessageRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .list_chat_media(chat_id, kind, limit)
            .unwrap_or_default()
    }

    pub fn search_messages(&self, chat_id: &str, query: &str, limit: i64) -> Vec<MessageRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .search_messages(chat_id, query, limit)
            .unwrap_or_default()
    }

    pub fn set_chat_muted(&self, chat_id: &str, muted: bool) {
        {
            let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let _ = s.storage.set_chat_muted(chat_id, muted);
            s.push_event(CoreEvent::ChatsUpdated);
        }
        let _ = self.cmd_tx.send(Command::SyncMutedGroups);
    }

    pub fn set_chat_pinned(&self, chat_id: &str, pinned: bool) {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let _ = s.storage.set_chat_pinned(chat_id, pinned);
        s.push_event(CoreEvent::ChatsUpdated);
    }

    pub fn send_rich_message(&self, chat_id: String, payload_json: String) {
        let _ = self.cmd_tx.send(Command::SendRichMessage {
            chat_id,
            payload_json,
        });
    }

    pub fn edit_message(&self, chat_id: String, token: u64, new_text: String) {
        let _ = self.cmd_tx.send(Command::EditMessage {
            chat_id,
            token,
            new_text,
        });
    }

    pub fn delete_message(&self, chat_id: String, token: u64, for_everyone: bool, silent: bool) {
        let _ = self.cmd_tx.send(Command::DeleteMessage {
            chat_id,
            token,
            for_everyone,
            silent,
        });
    }

    pub fn set_privacy_prefs(
        &self,
        keep_deleted: bool,
        keep_edit_history: bool,
        hide_typing: bool,
        hide_read_receipts: bool,
    ) {
        if let Ok(s) = self.shared.lock() {
            let _ = s.storage.set_meta_bool("morphe_keep_deleted", keep_deleted);
            let _ = s
                .storage
                .set_meta_bool("morphe_keep_edit_history", keep_edit_history);
            let _ = s.storage.set_meta_bool("morphe_hide_typing", hide_typing);
            let _ = s
                .storage
                .set_meta_bool("morphe_hide_read_receipts", hide_read_receipts);
        }
    }

    pub fn forward_message(&self, from_token: u64, target_chat_id: String) {
        let _ = self.cmd_tx.send(Command::ForwardMessage {
            from_token,
            target_chat_id,
        });
    }

    pub fn toggle_reaction(&self, token: u64, emoji: String) {
        let _ = self.cmd_tx.send(Command::ToggleReaction { token, emoji });
    }

    pub fn pin_message(&self, chat_id: String, token: u64, pinned: bool) {
        let _ = self.cmd_tx.send(Command::PinMessage {
            chat_id,
            token,
            pinned,
        });
    }

    pub fn toggle_note_checked(&self, token: u64) {
        let _ = self.cmd_tx.send(Command::ToggleNoteChecked { token });
    }

    pub fn vote_poll(&self, token: u64, option_index: usize) {
        let _ = self.cmd_tx.send(Command::VotePoll {
            token,
            option_index,
        });
    }

    pub fn send_bot_action(&self, chat_id: String, payload_json: String) {
        let _ = self.cmd_tx.send(Command::SendBotAction {
            chat_id,
            payload_json,
        });
    }

    pub fn request_last_online(&self, phones: Vec<String>) {
        if !phones.is_empty() {
            let _ = self.cmd_tx.send(Command::RequestLastOnline { phones });
        }
    }

    pub fn create_group(&self, name: String, members: Vec<String>) {
        let _ = self.cmd_tx.send(Command::CreateGroup { name, members });
    }

    pub fn group_add_members(&self, group_id: u64, members: Vec<String>) {
        let _ = self.cmd_tx.send(Command::GroupAddMembers { group_id, members });
    }

    pub fn group_remove_members(&self, group_id: u64, members: Vec<String>) {
        let _ = self
            .cmd_tx
            .send(Command::GroupRemoveMembers { group_id, members });
    }

    pub fn group_leave(&self, group_id: u64) {
        let _ = self.cmd_tx.send(Command::GroupLeave { group_id });
    }

    pub fn group_rename(&self, group_id: u64, new_name: String) {
        let _ = self
            .cmd_tx
            .send(Command::GroupRename { group_id, new_name });
    }

    pub fn set_chat_archived(&self, chat_id: &str, archived: bool) {
        let _ = self.cmd_tx.send(Command::SetChatArchived {
            chat_id: chat_id.to_string(),
            archived,
        });
    }

    pub fn clear_chat_history(&self, chat_id: &str) {
        let _ = self.cmd_tx.send(Command::ClearChatHistory {
            chat_id: chat_id.to_string(),
        });
    }

    pub fn delete_chat(&self, chat_id: &str) {
        let _ = self.cmd_tx.send(Command::DeleteChat {
            chat_id: chat_id.to_string(),
        });
    }

    pub fn add_contact(&self, phone: String, name: String) {
        let clean = phone.trim().to_string();
        if clean.is_empty() {
            return;
        }
        let display = if name.trim().is_empty() {
            clean.clone()
        } else {
            name.trim().to_string()
        };
        if let Ok(mut s) = self.shared.lock() {
            let _ = s.storage.upsert_contact(&ContactRecord {
                id: clean.clone(),
                phone_number: clean.clone(),
                member_id: String::new(),
                name: display.clone(),
                avatar_download_id: String::new(),
                avatar_local_path: String::new(),
                is_blocked: false,
            });
            let _ = s.storage.upsert_chat(&ChatRecord {
                id: format!("peer:{clean}"),
                is_group: false,
                group_id: 0,
                peer_number: clean,
                name: display,
                member_count: 2,
                ..Default::default()
            });
            s.push_event(CoreEvent::ChatsUpdated);
        }
    }

    pub fn rename_contact(&self, phone_or_id: &str, new_name: &str) {
        if let Ok(mut s) = self.shared.lock() {
            let _ = s.storage.rename_contact(phone_or_id, new_name.trim());
            s.push_event(CoreEvent::ChatsUpdated);
        }
    }

    pub fn set_contact_blocked(&self, phone_or_id: String, blocked: bool) {
        let _ = self.cmd_tx.send(Command::SetContactBlocked {
            phone_or_id,
            blocked,
        });
    }

    pub fn search_all_messages(&self, query: &str, limit: i64) -> Vec<MessageRecord> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .storage
            .search_all_messages(query, limit)
            .unwrap_or_default()
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(Command::Shutdown);
        if let Some(rt) = self
            .runtime
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// Performs the complete SN handshake (`89 -> 90 -> 91 -> 92 -> 2`) and activates encryption.
/// Automatically falls back to raw TCP port 5242 if Fake-TLS port 443 cannot connect.
pub async fn perform_sn_handshake(
    host: &str,
    port: u16,
    udid: &[u8; 20],
    user_key: &[u8; 32],
) -> Result<(SnConnection, LoginReplyMsg), EngineError> {
    perform_sn_handshake_with_e2ee(host, port, udid, user_key, &[0u8; 32], &[0u8; 64]).await
}

pub async fn perform_sn_handshake_with_e2ee(
    host: &str,
    port: u16,
    udid: &[u8; 20],
    user_key: &[u8; 32],
    e2ee_id_pub: &[u8; 32],
    e2ee_spk_pair: &[u8; 64],
) -> Result<(SnConnection, LoginReplyMsg), EngineError> {
    perform_sn_handshake_full(host, port, udid, user_key, e2ee_id_pub, e2ee_spk_pair, 0).await
}

pub async fn perform_sn_handshake_full(
    host: &str,
    port: u16,
    udid: &[u8; 20],
    user_key: &[u8; 32],
    e2ee_id_pub: &[u8; 32],
    e2ee_spk_pair: &[u8; 64],
    last_pg_token: u64,
) -> Result<(SnConnection, LoginReplyMsg), EngineError> {
    let channel = SecureChannel::new(udid, user_key);
    let mut conn = match tokio::time::timeout(
        Duration::from_secs(10),
        SnConnection::connect(host, port, channel.clone()),
    )
    .await
    {
        Ok(Ok(c)) => c,
        _ if port == DEFAULT_SN_PORT => tokio::time::timeout(
            Duration::from_secs(10),
            SnConnection::connect(host, crate::transport::FALLBACK_SN_PORT, channel),
        )
        .await
        .map_err(|_| EngineError::Protocol("TCP connect timeout".into()))??,
        Ok(Err(e)) => return Err(EngineError::Transport(e)),
        Err(_) => return Err(EngineError::Protocol("TCP connect timeout".into())),
    };

    let sys_type = current_system_type();
    // 1. Send CSecureLoginMsg (opcode 89) with persisted last_pg_token
    let login_body = encode_secure_login_with_pg_token(0, udid, sys_type, last_pg_token);
    let seq1 = conn.alloc_seq();
    conn.send_packet(OP_SECURE_LOGIN, seq1, 0, &login_body).await?;

    // 2. Receive CLoginChallengeMsg (opcode 90)
    let (ch_hdr, ch_body) = tokio::time::timeout(Duration::from_secs(15), conn.recv_packet())
        .await
        .map_err(|_| EngineError::Protocol("timeout waiting for CLoginChallengeMsg".into()))??;
    if ch_hdr.opcode != OP_LOGIN_CHALLENGE {
        return Err(EngineError::Protocol(format!(
            "expected opcode {OP_LOGIN_CHALLENGE}, got {}",
            ch_hdr.opcode
        )));
    }
    let challenge = LoginChallengeMsg::decode(&ch_body)
        .map_err(|e| EngineError::Protocol(format!("decode challenge failed: {e}")))?;

    // 3. Compute MAC, send CLoginResponseMsg (opcode 91), derive transport session keys
    let mac = conn.channel.compute_login_response_mac(
        udid,
        PROTOCOL_VERSION,
        sys_type,
        APP_VER_PACKED,
        1,
        &challenge.challenge,
    );
    let resp_body = encode_login_response_with_pg_token(
        udid,
        sys_type,
        &mac,
        e2ee_id_pub,
        e2ee_spk_pair,
        last_pg_token,
    );
    let seq2 = conn.alloc_seq();
    conn.send_packet(OP_LOGIN_RESPONSE, seq2, 0, &resp_body).await?;
    conn.channel.derive_session_keys(&challenge.challenge);

    // 4. Receive CLoginDoneMsg (opcode 92) — signals switch to CSecureEncoder2/CSecureDecoder2
    let (done_hdr, done_body) = tokio::time::timeout(Duration::from_secs(15), conn.recv_packet())
        .await
        .map_err(|_| EngineError::Protocol("timeout waiting for CLoginDoneMsg".into()))??;
    if done_hdr.opcode == OP_LOGIN_DONE {
        let mode = if done_body.len() >= 2 {
            u16::from_le_bytes([done_body[0], done_body[1]])
        } else {
            1
        };
        if mode == 0 {
            return Err(EngineError::Protocol(
                "server requested legacy Huffman cipher (mode 0)".into(),
            ));
        }
        conn.enable_encryption();
    } else if done_hdr.opcode == OP_LOGIN_REPLY {
        // Fallback in case a server ever replies directly with plaintext CLoginReplyMsg
        let reply = LoginReplyMsg::decode(&done_body)
            .map_err(|e| EngineError::Protocol(format!("decode login reply failed: {e}")))?;
        conn.cid = reply.cid;
        conn.enable_encryption();
        return Ok((conn, reply));
    } else {
        return Err(EngineError::Protocol(format!(
            "expected CLoginDoneMsg ({OP_LOGIN_DONE}), got {} (len={}, body={})",
            done_hdr.opcode,
            done_body.len(),
            hex::encode(&done_body[..done_body.len().min(64)])
        )));
    }

    // 5. Receive encrypted CLoginReplyMsg (opcode 2) via CSecureDecoder2
    let (rep_hdr, rep_body) = tokio::time::timeout(Duration::from_secs(15), conn.recv_packet())
        .await
        .map_err(|_| EngineError::Protocol("timeout waiting for CLoginReplyMsg".into()))??;
    if rep_hdr.opcode != OP_LOGIN_REPLY {
        return Err(EngineError::Protocol(format!(
            "expected CLoginReplyMsg ({OP_LOGIN_REPLY}), got {} (len={}, body={})",
            rep_hdr.opcode,
            rep_body.len(),
            hex::encode(&rep_body[..rep_body.len().min(64)])
        )));
    }
    let reply = LoginReplyMsg::decode(&rep_body)
        .map_err(|e| EngineError::Protocol(format!("decode login reply failed: {e}")))?;

    conn.cid = reply.cid;
    Ok((conn, reply))
}

fn trace_log(_shared: &Arc<Mutex<SharedState>>, line: &str) {
    let log_path = TRACE_LOG_PATH
        .get()
        .and_then(|m| m.lock().unwrap_or_else(|e| e.into_inner()).clone());
    if let Some(log_path) = log_path {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
        {
            use std::io::Write;
            let _ = writeln!(f, "{} {}", now_unix_secs(), line);
        }
    }
}

fn new_ka_interval(secs: u64) -> tokio::time::Interval {
    let dur = Duration::from_secs(secs.clamp(15, 60));
    let mut iv = tokio::time::interval_at(tokio::time::Instant::now() + dur, dur);
    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    iv
}

async fn run_engine_loop(
    shared: Arc<Mutex<SharedState>>,
    mut cmd_rx: mpsc::UnboundedReceiver<Command>,
) {
    let web = match WebApiClient::new() {
        Ok(w) => w,
        Err(e) => {
            if let Ok(mut s) = shared.lock() {
                s.set_state("error", false, &format!("WebApi init failed: {e}"));
            }
            return;
        }
    };

    let mut conn: Option<SnConnection> = None;
    let mut active_udid: [u8; 20] = [0u8; 20];
    let mut pending_qr: Option<(QrKeyPair, [u8; 20], String)> = None;
    let mut keep_alive_secs: u64 = 25;
    let mut reconnect_at: Option<tokio::time::Instant> = None;
    let mut reconnect_failures: u32 = 0;
    let dl_sem = Arc::new(tokio::sync::Semaphore::new(4));

    // Auto-connect if we already have an activated account in vitter.db
    let initial_acc = shared
        .lock()
        .ok()
        .and_then(|s| s.storage.load_account().ok().flatten());
    if let Some(acc) = initial_acc {
        if acc.activated && !acc.udid_hex.is_empty() && !acc.device_key_hex.is_empty() {
            if let (Ok(u), Ok(k)) = (
                decode_udid_hex(&acc.udid_hex),
                decode_device_key_hex(&acc.device_key_hex),
            ) {
                active_udid = u;
                match connect_authenticated(&shared, &u, &k).await {
                    Ok((c, ka)) => {
                        keep_alive_secs = ka.clamp(15, 60);
                        conn = Some(c);
                    }
                    Err(e) => {
                        trace_log(&shared, &format!("INIT_CONNECT_ERR: {e}"));
                        reconnect_failures = 1;
                        reconnect_at = Some(tokio::time::Instant::now() + Duration::from_secs(2));
                        if let Ok(mut s) = shared.lock() {
                            s.set_state("reconnecting", false, "");
                        }
                    }
                }
            }
        }
    }

    let mut ka_interval = new_ka_interval(keep_alive_secs);

    loop {
        if let Some(ref mut sn) = conn {
            reconnect_at = None;
            reconnect_failures = 0;
            tokio::select! {
                pkt = sn.recv_packet() => {
                    match pkt {
                        Ok((hdr, body)) => {
                            let should_reconnect = handle_incoming_packet(
                                &shared,
                                &web,
                                sn,
                                &active_udid,
                                &mut pending_qr,
                                &hdr,
                                &body,
                            ).await;
                            match should_reconnect {
                                Some(IncomingAction::ReconnectActivated(new_udid, new_key)) => {
                                    // Activation succeeded! Reconnect with the real device key.
                                    drop(conn.take());
                                    active_udid = new_udid;
                                    match connect_authenticated(&shared, &new_udid, &new_key).await {
                                        Ok((c, ka)) => {
                                            keep_alive_secs = ka.clamp(15, 60);
                                            ka_interval = new_ka_interval(keep_alive_secs);
                                            conn = Some(c);
                                        }
                                        Err(e) => {
                                            trace_log(&shared, &format!("POST_ACT_CONNECT_ERR: {e}"));
                                            reconnect_at = Some(tokio::time::Instant::now() + Duration::from_secs(2));
                                            if let Ok(mut s) = shared.lock() {
                                                s.set_state("error", false, &e.to_string());
                                            }
                                        }
                                    }
                                }
                                Some(IncomingAction::DisconnectReconnect) => {
                                    drop(conn.take());
                                    reconnect_at = Some(tokio::time::Instant::now() + Duration::from_secs(2));
                                }
                                Some(IncomingAction::UnlinkedLogout) => {
                                    drop(conn.take());
                                    pending_qr = None;
                                    reconnect_at = None;
                                }
                                None => {}
                            }
                        }
                        Err(e) => {
                            trace_log(&shared, &format!("RECV_ERR: {e}"));
                            conn = None;
                            reconnect_at = Some(tokio::time::Instant::now() + Duration::from_secs(2));
                            if let Ok(mut s) = shared.lock() {
                                if let Ok(failed_chats) = s
                                    .storage
                                    .mark_stale_pending_messages_failed(now_unix_millis() as i64 + 1)
                                {
                                    for cid in failed_chats {
                                        s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                                    }
                                }
                                if s.status.activated {
                                    // Transient disconnect — auto-reconnect silently without sticking a red banner
                                    s.set_state("reconnecting", false, "");
                                } else {
                                    s.set_state("disconnected", false, &e.to_string());
                                }
                            }
                        }
                    }
                }
                _ = ka_interval.tick() => {
                    if let Ok(mut s) = shared.lock() {
                        let cutoff = now_unix_millis().saturating_sub(15_000) as i64;
                        if let Ok(failed_chats) = s.storage.mark_stale_pending_messages_failed(cutoff) {
                            if !failed_chats.is_empty() {
                                for cid in failed_chats {
                                    s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                                }
                                s.push_event(CoreEvent::ChatsUpdated);
                                s.push_event(CoreEvent::Error {
                                    message: "Message not confirmed by Viber server (timeout)".into(),
                                });
                            }
                        }
                    }
                    let pg_tok = shared.lock().map(|s| s.last_pg_token).unwrap_or(0);
                    let seq = sn.alloc_seq();
                    if let Err(e) = sn
                        .send_packet(
                            OP_KEEP_ALIVE,
                            seq,
                            0,
                            &encode_keep_alive_with_pg_token(pg_tok),
                        )
                        .await
                    {
                        trace_log(&shared, &format!("KA_TX_ERR: {e}"));
                        conn = None;
                        reconnect_at = Some(tokio::time::Instant::now() + Duration::from_secs(2));
                        if let Ok(mut s) = shared.lock() {
                            s.set_state("reconnecting", false, "");
                        }
                    }
                }
                cmd = cmd_rx.recv() => {
                    match cmd {
                        None | Some(Command::Shutdown) => {
                            let in_flight = shared.lock().map(|s| s.sync_history_in_flight).unwrap_or(false);
                            if in_flight {
                                let cancel_json = sync_history_canceled_json(&active_udid);
                                let _ = send_sync_history_json(&shared, sn, &active_udid, &cancel_json).await;
                                if let Ok(mut s) = shared.lock() {
                                    s.sync_history_in_flight = false;
                                }
                            }
                            break;
                        }
                        Some(c) => {
                            if handle_command(c, &shared, &web, &dl_sem, &mut conn, &mut active_udid, &mut pending_qr, &mut keep_alive_secs).await {
                                ka_interval = new_ka_interval(keep_alive_secs);
                            }
                        }
                    }
                }
            }
        } else {
            // Not currently connected: wait for command or retry if activated (deadline persists across commands!)
            let is_activated = shared.lock().map(|s| s.status.activated).unwrap_or(false);
            if is_activated {
                let deadline = *reconnect_at
                    .get_or_insert_with(|| tokio::time::Instant::now() + Duration::from_secs(2));
                tokio::select! {
                    cmd = cmd_rx.recv() => {
                        match cmd {
                            None | Some(Command::Shutdown) => break,
                            Some(c) => {
                                if handle_command(c, &shared, &web, &dl_sem, &mut conn, &mut active_udid, &mut pending_qr, &mut keep_alive_secs).await {
                                    ka_interval = new_ka_interval(keep_alive_secs);
                                }
                            }
                        }
                    }
                    _ = tokio::time::sleep_until(deadline) => {
                        let acc = shared.lock().ok().and_then(|s| s.storage.load_account().ok().flatten());
                        if let Some(acc) = acc {
                            if acc.activated {
                                if let (Ok(u), Ok(k)) = (decode_udid_hex(&acc.udid_hex), decode_device_key_hex(&acc.device_key_hex)) {
                                    active_udid = u;
                                    match connect_authenticated(&shared, &u, &k).await {
                                        Ok((c, ka)) => {
                                            trace_log(&shared, "RECONNECT_OK");
                                            keep_alive_secs = ka.clamp(15, 60);
                                            ka_interval = new_ka_interval(keep_alive_secs);
                                            reconnect_at = None;
                                            reconnect_failures = 0;
                                            conn = Some(c);
                                        }
                                        Err(e) => {
                                            reconnect_failures = reconnect_failures.saturating_add(1);
                                            let backoff = (2u64 * (reconnect_failures as u64)).clamp(2, 10);
                                            reconnect_at = Some(tokio::time::Instant::now() + Duration::from_secs(backoff));
                                            trace_log(&shared, &format!("RECONNECT_ERR(#{reconnect_failures}): {e}"));
                                            if let Ok(mut s) = shared.lock() {
                                                let err_msg = if reconnect_failures >= 3 {
                                                    format!("Reconnecting failed: {e}")
                                                } else {
                                                    String::new()
                                                };
                                                s.set_state("reconnecting", false, &err_msg);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                reconnect_at = None;
                match cmd_rx.recv().await {
                    None | Some(Command::Shutdown) => break,
                    Some(c) => {
                        if handle_command(c, &shared, &web, &dl_sem, &mut conn, &mut active_udid, &mut pending_qr, &mut keep_alive_secs).await {
                            ka_interval = new_ka_interval(keep_alive_secs);
                        }
                    }
                }
            }
        }
    }
}

async fn send_sync_history_json(
    shared: &Arc<Mutex<SharedState>>,
    sn: &mut SnConnection,
    active_udid: &[u8; 20],
    json: &str,
) -> (bool, bool) {
    let seq = sn.alloc_seq();
    let encrypted_opt = shared.lock().ok().and_then(|mut s| {
        let res = s.e2ee.encrypt_sync_data(json.as_bytes());
        if res.is_some() {
            let path = s.e2ee_path.clone();
            s.e2ee.save(&path);
        }
        res
    });
    if let Some((ct, tag, rmap)) = encrypted_opt {
        let body = encode_sync_data_to_my_devices_encrypted(
            active_udid,
            &ct,
            &tag,
            &rmap,
            0,
            1,
            seq,
            0,
        );
        let ok = sn
            .send_packet(OP_SYNC_DATA_TO_MY_DEVICES, seq, 0, &body)
            .await
            .is_ok();
        (ok, true)
    } else {
        let body = encode_sync_data_to_my_devices(active_udid, json.as_bytes(), 0, 1 | 4, seq, 0);
        let ok = sn
            .send_packet(OP_SYNC_DATA_TO_MY_DEVICES, seq, 0, &body)
            .await
            .is_ok();
        (ok, false)
    }
}

/// Starts a clean `SyncHistory` handshake: sends `Action: "Canceled"` first to clear any
/// stale pending approval session on the phone (which otherwise causes instant `Status: "Rejected"`),
/// waits briefly, then sends `Action: "Handshake"`.
async fn start_sync_history_clean(
    shared: &Arc<Mutex<SharedState>>,
    sn: &mut SnConnection,
    active_udid: &[u8; 20],
) -> (bool, bool) {
    let has_e2ee_peer = shared
        .lock()
        .map(|s| !s.e2ee.own_device_sessions.is_empty())
        .unwrap_or(false);
    if has_e2ee_peer {
        let cancel_json = sync_history_canceled_json(active_udid);
        let (c_ok, c_enc) = send_sync_history_json(shared, sn, active_udid, &cancel_json).await;
        trace_log(shared, &format!("TX_SYNC_CANCEL_483: ok={c_ok} enc={c_enc}"));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    if let Ok(mut s) = shared.lock() {
        s.sync_history_in_flight = true;
        s.last_sync_request_ts = 0;
        s.push_event(CoreEvent::SyncProgress {
            stage: "Contacting phone for chat history sync...".into(),
            percent: 30,
        });
    }
    let json = sync_history_handshake_json(active_udid);
    send_sync_history_json(shared, sn, active_udid, &json).await
}

async fn connect_authenticated(
    shared: &Arc<Mutex<SharedState>>,
    udid: &[u8; 20],
    user_key: &[u8; 32],
) -> Result<(SnConnection, u64), EngineError> {
    let (id_pub, spk_pair, last_pg_token) = if let Ok(mut s) = shared.lock() {
        s.initial_backlog_done = false;
        s.connected_at_ms = now_unix_millis() as i64;
        s.set_state("connecting", false, "");
        let pg_tok = s.last_pg_token;
        if let Some(id_pub) = s.e2ee.account_id_pub() {
            let spk = s.e2ee.generate_prekeys(1)[0];
            let path = s.e2ee_path.clone();
            s.e2ee.save(&path);
            (id_pub, spk, pg_tok)
        } else {
            ([0u8; 32], [0u8; 64], pg_tok)
        }
    } else {
        ([0u8; 32], [0u8; 64], 0)
    };
    let (mut sn, reply) = perform_sn_handshake_full(
        DEFAULT_SN_HOST,
        DEFAULT_SN_PORT,
        udid,
        user_key,
        &id_pub,
        &spk_pair,
        last_pg_token,
    )
    .await?;
    trace_log(
        shared,
        &format!(
            "LOGIN_REPLY: cid={} status={} ka={} enc={} flags={} has_mid={}",
            reply.cid,
            reply.login_status,
            reply.keep_alive_interval,
            reply.encode_type,
            reply.flags,
            !reply.member_id.is_empty()
        ),
    );
    if reply.login_status != 0 || reply.cid == 0 {
        return Err(EngineError::Protocol(format!(
            "SN login rejected: status={} cid={}",
            reply.login_status, reply.cid
        )));
    }

    if let Ok(mut s) = shared.lock() {
        if !reply.download_url.is_empty() {
            s.download_url = reply.download_url.clone();
        }
        if !reply.member_id.is_empty() {
            s.status.member_id = reply.member_id.clone();
        }
        s.status.activated = true;
        s.status.qr_uri.clear();
        if let Ok(Some(mut acc)) = s.storage.load_account() {
            if !reply.member_id.is_empty() {
                acc.member_id = reply.member_id.clone();
            }
            if !reply.encrypted_member_id.is_empty() {
                acc.encrypted_member_id = reply.encrypted_member_id.clone();
            }
            let _ = s.storage.save_account(&acc);
        }
        s.set_state("ready", true, "");
    }

    // Send immediate KeepAlive probe carrying persisted last_pg_token; if server flags bit 6 (0x40) is set, send 292 ACK to unlock IM2 routing
    let pg_tok = shared.lock().map(|s| s.last_pg_token).unwrap_or(0);
    let seq_ka = sn.alloc_seq();
    let r_ka = sn
        .send_packet(
            OP_KEEP_ALIVE,
            seq_ka,
            0,
            &encode_keep_alive_with_pg_token(pg_tok),
        )
        .await;
    let mut r_292 = false;
    if (reply.flags & 0x40) != 0 {
        let mut ack = Vec::with_capacity(9);
        ack.extend_from_slice(&0u64.to_le_bytes());
        ack.push(1u8);
        let seq_292 = sn.alloc_seq();
        r_292 = sn
            .send_packet(OP_SECURE_SECRET_SYNC_ACK, seq_292, 0, &ack)
            .await
            .is_ok();
    }
    trace_log(
        shared,
        &format!("TX_INIT: cid={} ka={} seq_ka={} tx292={}", sn.cid, r_ka.is_ok(), seq_ka, r_292),
    );

    let ka = if reply.keep_alive_interval > 0 {
        reply.keep_alive_interval as u64
    } else {
        25
    };
    Ok((sn, ka))
}

async fn handle_command(
    cmd: Command,
    shared: &Arc<Mutex<SharedState>>,
    web: &WebApiClient,
    dl_sem: &Arc<tokio::sync::Semaphore>,
    conn: &mut Option<SnConnection>,
    active_udid: &mut [u8; 20],
    pending_qr: &mut Option<(QrKeyPair, [u8; 20], String)>,
    keep_alive_secs: &mut u64,
) -> bool {
    match cmd {
        Command::StartQrLogin => {
            *conn = None;
            if let Ok(mut s) = shared.lock() {
                s.set_state("starting_qr", false, "");
            }
            let udid = generate_udid();
            let udid_hex = hex::encode(udid);
            let qr_keys = QrKeyPair::generate();
            let qr_uri = format!(
                "viber://auth?u={}&k={}&r=1&v=2",
                udid_hex,
                qr_keys.public_key_viber_b64()
            );

            // 1. SecondaryPreRegister WebAPI
            let pre_reg = match web.secondary_pre_register(&udid_hex).await {
                Ok(r) => r,
                Err(e) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state("error", false, &format!("PreRegister failed: {e}"));
                    }
                    return false;
                }
            };

            // 2. Connect to SN in pre-registration mode (`[0x55; 32]`)
            match perform_sn_handshake(DEFAULT_SN_HOST, DEFAULT_SN_PORT, &udid, &PREREG_USER_KEY).await {
                Ok((sn, reply)) => {
                    *active_udid = udid;
                    *pending_qr = Some((qr_keys, udid, udid_hex.clone()));
                    *conn = Some(sn);
                    *keep_alive_secs = (reply.keep_alive_interval as u64).clamp(15, 60);
                    if let Ok(mut s) = shared.lock() {
                        s.status.qr_uri = qr_uri.clone();
                        s.set_state("waiting_qr_scan", true, "");
                        s.push_event(CoreEvent::QrReady {
                            qr_uri,
                            udid_hex,
                            ttl_seconds: pre_reg.qr_code_ttl,
                        });
                    }
                    true
                }
                Err(e) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state("error", false, &format!("SN pre-reg handshake failed: {e}"));
                    }
                    false
                }
            }
        }
        Command::SendMessage { chat_id, text } => {
            let Some(sn) = conn.as_mut() else {
                if let Ok(mut s) = shared.lock() {
                    s.push_event(CoreEvent::Error {
                        message: "Not connected to Viber SN".into(),
                    });
                }
                return false;
            };
            let seq = sn.alloc_seq();
            let temp_token = now_unix_millis() * 1000 + (seq as u64);
            let now_ms = now_unix_millis() as i64;

            let is_group = chat_id.starts_with("group:");
            let (op_used, body_len, send_res) = if is_group {
                let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                let body = encode_send_group_message(active_udid, gid, seq, &text, 0, "", "");
                let blen = body.len();
                (
                    OP_SEND_GROUP_MSG,
                    blen,
                    sn.send_packet(OP_SEND_GROUP_MSG, seq, 0, &body).await,
                )
            } else {
                let raw_peer = chat_id.trim_start_matches("peer:");
                let resolved_peer = if raw_peer.ends_with('=') {
                    shared
                        .lock()
                        .ok()
                        .and_then(|s| s.storage.resolve_phone_by_mid(raw_peer))
                        .unwrap_or_else(|| raw_peer.to_string())
                } else {
                    raw_peer.to_string()
                };
                let to_number = if !resolved_peer.starts_with('+')
                    && resolved_peer.len() >= 7
                    && resolved_peer.bytes().all(|b| b.is_ascii_digit())
                {
                    format!("+{resolved_peer}")
                } else {
                    resolved_peer
                };
                let body = encode_send_message(active_udid, &to_number, &text, seq, 0, "", "");
                let blen = body.len();
                (
                    OP_SEND_MESSAGE,
                    blen,
                    sn.send_packet(OP_SEND_MESSAGE, seq, 0, &body).await,
                )
            };
            trace_log(
                shared,
                &format!(
                    "TX_SEND: op={op_used} seq={seq} len={body_len} ok={}",
                    send_res.is_ok()
                ),
            );

            if let Ok(mut s) = shared.lock() {
                let my_phone = s.status.phone_number.clone();
                let my_name = if s.status.display_name.is_empty()
                    || s.status.display_name == s.status.phone_number
                {
                    "You".to_string()
                } else {
                    s.status.display_name.clone()
                };
                let _ = s.storage.upsert_message(&MessageRecord {
                    token: temp_token,
                    seq,
                    chat_id: chat_id.clone(),
                    sender_id: my_phone,
                    sender_name: my_name,
                    body: text,
                    media_type: 0,
                    download_id: String::new(),
                    bucket: String::new(),
                    local_path: String::new(),
                    timestamp: now_ms,
                    is_outgoing: true,
                    status: if send_res.is_ok() { 0 } else { -1 },
                    thumb_path: String::new(),
                    enc_params_hex: String::new(),
                    msg_info: String::new(),
                    lat: 0,
                    lon: 0,
                    duration: 0,
                    ..Default::default()
                });
                s.push_event(CoreEvent::MessagesUpdated { chat_id });
                s.push_event(CoreEvent::ChatsUpdated);
                if let Err(e) = send_res {
                    s.push_event(CoreEvent::Error {
                        message: format!("Send failed: {e}"),
                    });
                }
            }
            false
        }
        Command::SendRichMessage {
            chat_id,
            payload_json,
        } => {
            let Some(sn) = conn.as_mut() else {
                if let Ok(mut s) = shared.lock() {
                    s.push_event(CoreEvent::Error {
                        message: "Not connected to Viber SN".into(),
                    });
                }
                return false;
            };
            let payload: serde_json::Value =
                serde_json::from_str(&payload_json).unwrap_or_else(|_| serde_json::json!({}));
            let mut text = payload
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut media_type = payload
                .get("media_type")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u8;
            let mut object_id: u64 = 0;
            let download_id = payload
                .get("download_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut bucket = payload
                .get("bucket")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let enc_params_hex = String::new();
            let mut local_path = String::new();
            let mut thumb_path = String::new();
            let mut inline_thumb: Vec<u8> = Vec::new();
            let lat = payload.get("lat").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let lon = payload.get("lon").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let duration = payload
                .get("duration")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let mut ex_flags = payload
                .get("ex_flags")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let mut msg_info_val: serde_json::Value = payload
                .get("msg_info")
                .and_then(|v| {
                    if let Some(s) = v.as_str() {
                        serde_json::from_str(s).ok()
                    } else if v.is_object() {
                        Some(v.clone())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| serde_json::json!({}));

            // 1. Optional local file upload -> encrypt via Viber AES-256-CBC+HMAC and upload to CDN
            let local_file_path = payload
                .get("local_file_path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if !local_file_path.is_empty() {
                let src = std::path::PathBuf::from(&local_file_path);
                match std::fs::read(&src) {
                    Ok(raw_bytes) => {
                        let file_name = src
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("file.bin")
                            .to_string();
                        let ext = src
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("bin")
                            .to_ascii_lowercase();
                        if media_type == 0 {
                            media_type = match ext.as_str() {
                                "jpg" | "jpeg" | "png" | "webp" | "bmp" => 1,
                                "gif" => 6,
                                "mp4" | "mov" | "mkv" | "webm" => 3,
                                "m4a" | "mp3" | "wav" | "ogg" | "opus" => 2,
                                _ => 10,
                            };
                        }
                        let (media_dir, udid_hex_local, my_phone) = shared
                            .lock()
                            .ok()
                            .map(|s| {
                                (
                                    s.media_dir.clone(),
                                    hex::encode(*active_udid),
                                    s.status.phone_number.clone(),
                                )
                            })
                            .unwrap_or_default();
                        let up_seq = sn.alloc_seq();
                        match web
                            .upload_viber_media(
                                &raw_bytes,
                                &udid_hex_local,
                                &my_phone,
                                current_system_type(),
                                up_seq,
                                media_type,
                                &ext,
                            )
                            .await
                        {
                            Ok((obj_id, bkt)) => {
                                object_id = obj_id;
                                bucket = bkt;
                                trace_log(
                                    shared,
                                    &format!("MEDIA_UPLOAD_OK: obj={obj_id} mt={media_type} bytes={}", raw_bytes.len()),
                                );
                            }
                            Err(e) => {
                                trace_log(shared, &format!("MEDIA_UPLOAD_ERR: {e}"));
                                if let Ok(mut s) = shared.lock() {
                                    s.push_event(CoreEvent::Error {
                                        message: format!("Media upload failed: {e}"),
                                    });
                                }
                                // Do NOT send a broken media message with empty ObjectID
                                return false;
                            }
                        }
                        let img_preview = if media_type == 1 || media_type == 6 {
                            build_viber_image_preview(&raw_bytes)
                        } else {
                            None
                        };
                        let img_dims = img_preview.as_ref().map(|(w, h, _)| (*w, *h));
                        if let Some((_, _, thumb_bytes)) = img_preview {
                            if !thumb_bytes.is_empty() {
                                inline_thumb = thumb_bytes;
                            }
                        }
                        if inline_thumb.is_empty() && media_type == 1 && raw_bytes.len() <= 8 * 1024 {
                            inline_thumb = raw_bytes.clone();
                        }
                        // Persist local copy + thumbnail in media cache so our own bubble shows it immediately
                        let _ = std::fs::create_dir_all(&media_dir);
                        let local_name = if object_id > 0 {
                            format!("{object_id}.{ext}")
                        } else {
                            format!("out_{}.{ext}", now_unix_millis())
                        };
                        let cached = media_dir.join(local_name);
                        if std::fs::write(&cached, &raw_bytes).is_ok() {
                            local_path = cached.to_string_lossy().into_owned();
                        }
                        if !inline_thumb.is_empty() {
                            let thumb_name = if object_id > 0 {
                                format!("thumb_{object_id}.jpg")
                            } else {
                                format!("thumb_out_{}.jpg", now_unix_millis())
                            };
                            let cached_thumb = media_dir.join(thumb_name);
                            if std::fs::write(&cached_thumb, &inline_thumb).is_ok() {
                                thumb_path = cached_thumb.to_string_lossy().into_owned();
                            }
                        }
                        if let Some(obj) = msg_info_val.as_object_mut() {
                            let file_hash = base64::engine::general_purpose::STANDARD
                                .encode(crate::web_api::md5_rfc1321(&raw_bytes));
                            let content_type = match media_type {
                                1 => "PIC",
                                3 | 14 => "VIDEO",
                                6 => "GIF",
                                2 | 9 => "AUDIO",
                                _ => "FILE",
                            };
                            let mut file_info = serde_json::json!({
                                "ContentType": content_type,
                                "FileName": file_name,
                                "FileSize": raw_bytes.len(),
                                "OrigSize": raw_bytes.len(),
                                "FileExt": ext,
                                "FileHash": file_hash,
                            });
                            if let Some((w, h)) = img_dims {
                                if let Some(fi) = file_info.as_object_mut() {
                                    fi.insert(
                                        "mediaInfo".to_string(),
                                        serde_json::json!({
                                            "Width": w,
                                            "Height": h,
                                            "MediaType": if media_type == 6 { "gif" } else { "image" },
                                            "isSendImageInHd": false,
                                        }),
                                    );
                                }
                            }
                            obj.insert("fileInfo".to_string(), file_info);
                        }
                    }
                    Err(e) => {
                        if let Ok(mut s) = shared.lock() {
                            s.push_event(CoreEvent::Error {
                                message: format!("Cannot read file: {e}"),
                            });
                        }
                        return false;
                    }
                }
            }

            // 2. Reply metadata
            if let Some(reply_token) = payload.get("reply_to_token").and_then(|v| v.as_u64()) {
                if reply_token > 0 {
                    let reply_sender = payload
                        .get("reply_sender")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let reply_preview = payload
                        .get("reply_preview")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if let Some(obj) = msg_info_val.as_object_mut() {
                        obj.insert(
                            "reply".to_string(),
                            serde_json::json!({
                                "token": reply_token.to_string(),
                                "sender": reply_sender,
                                "text": reply_preview,
                            }),
                        );
                    }
                }
            }

            // 3. @mentions metadata
            if let Some(mentions) = payload.get("mentions").and_then(|v| v.as_array()) {
                if !mentions.is_empty() {
                    ex_flags |= 1 << 2; // SM_EX_MENTION
                    if let Some(obj) = msg_info_val.as_object_mut() {
                        obj.insert("mentions".to_string(), serde_json::Value::Array(mentions.clone()));
                    }
                }
            }

            // 4. Automatic OpenGraph Link Preview when plain text contains an http(s) URL
            if media_type == 0 && !text.is_empty() {
                if let Some(found_url) = extract_first_url(&text) {
                    if let Some((og_title, og_desc, og_img)) = web.fetch_link_preview(&found_url).await {
                        media_type = 8;
                        if let Some(obj) = msg_info_val.as_object_mut() {
                            obj.insert("URL".to_string(), serde_json::json!(found_url));
                            obj.insert("Title".to_string(), serde_json::json!(og_title));
                            obj.insert("Text".to_string(), serde_json::json!(og_desc));
                            if !og_img.is_empty() {
                                obj.insert("ThumbnailURL".to_string(), serde_json::json!(og_img));
                            }
                        }
                    }
                }
            }

            let msg_info_str = if msg_info_val
                .as_object()
                .map(|m| m.is_empty())
                .unwrap_or(true)
            {
                String::new()
            } else {
                serde_json::to_string(&msg_info_val).unwrap_or_default()
            };

            let seq = sn.alloc_seq();
            let temp_token = now_unix_millis() * 1000 + (seq as u64);
            let now_ms = now_unix_millis() as i64;

            let is_group = chat_id.starts_with("group:");
            let opts = SendMessageOptions {
                media_type,
                object_id,
                download_id: &download_id,
                bucket: &bucket,
                msg_info: &msg_info_str,
                lat,
                lon,
                duration,
                thumbnail: &[],
                large_thumbnail: &inline_thumb,
                flags: 0,
                ex_flags: ex_flags as u64,
                ..Default::default()
            };

            let (op_used, body_len, send_res) = if is_group {
                let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                let body = encode_send_group_message_with_options(active_udid, gid, seq, &text, &opts);
                let blen = body.len();
                (
                    OP_SEND_GROUP_MSG,
                    blen,
                    sn.send_packet(OP_SEND_GROUP_MSG, seq, 0, &body).await,
                )
            } else {
                let to_number = resolve_outgoing_peer(shared, &chat_id);
                let body = encode_send_message_with_options(active_udid, &to_number, &text, seq, &opts);
                let blen = body.len();
                (
                    OP_SEND_MESSAGE,
                    blen,
                    sn.send_packet(OP_SEND_MESSAGE, seq, 0, &body).await,
                )
            };
            trace_log(
                shared,
                &format!(
                    "TX_SEND_RICH: op={op_used} mt={media_type} seq={seq} len={body_len} ok={}",
                    send_res.is_ok()
                ),
            );

            if let Ok(mut s) = shared.lock() {
                let my_phone = s.status.phone_number.clone();
                let my_name = if s.status.display_name.is_empty()
                    || s.status.display_name == s.status.phone_number
                {
                    "You".to_string()
                } else {
                    s.status.display_name.clone()
                };
                if text.is_empty() && media_type == 5 {
                    text = String::new();
                }
                let _ = s.storage.upsert_message(&MessageRecord {
                    token: temp_token,
                    seq,
                    chat_id: chat_id.clone(),
                    sender_id: my_phone,
                    sender_name: my_name,
                    body: text,
                    media_type,
                    download_id: if !download_id.is_empty() {
                        download_id
                    } else if object_id > 0 {
                        object_id.to_string()
                    } else {
                        String::new()
                    },
                    bucket,
                    local_path,
                    timestamp: now_ms,
                    is_outgoing: true,
                    status: if send_res.is_ok() { 0 } else { -1 },
                    thumb_path,
                    enc_params_hex,
                    msg_info: msg_info_str,
                    lat,
                    lon,
                    duration,
                    ..Default::default()
                });
                s.push_event(CoreEvent::MessagesUpdated { chat_id });
                s.push_event(CoreEvent::ChatsUpdated);
                if let Err(e) = send_res {
                    s.push_event(CoreEvent::Error {
                        message: format!("Send failed: {e}"),
                    });
                }
            }
            false
        }
        Command::EditMessage {
            chat_id,
            token,
            new_text,
        } => {
            if let Ok(mut s) = shared.lock() {
                if let Ok(Some(cid)) = s.storage.edit_message(token, &new_text) {
                    s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            }
            // Also notify Viber SN with edited msg_info if connected
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let edit_info = serde_json::json!({
                    "edit": { "token": token.to_string() }
                })
                .to_string();
                let opts = SendMessageOptions {
                    msg_info: &edit_info,
                    ..Default::default()
                };
                if chat_id.starts_with("group:") {
                    let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                    let body = encode_send_group_message_with_options(active_udid, gid, seq, &new_text, &opts);
                    let _ = sn.send_packet(OP_SEND_GROUP_MSG, seq, 0, &body).await;
                } else {
                    let to_number = resolve_outgoing_peer(shared, &chat_id);
                    let body = encode_send_message_with_options(active_udid, &to_number, &new_text, seq, &opts);
                    let _ = sn.send_packet(OP_SEND_MESSAGE, seq, 0, &body).await;
                }
            }
            false
        }
        Command::DeleteMessage {
            chat_id,
            token,
            for_everyone,
            silent,
        } => {
            if for_everyone {
                if let Some(sn) = conn.as_mut() {
                    let seq = sn.alloc_seq();
                    let (peer, gid) = if chat_id.starts_with("group:") {
                        (
                            String::new(),
                            chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0),
                        )
                    } else {
                        (resolve_outgoing_peer(shared, &chat_id), 0)
                    };
                    let body = encode_delete_message(active_udid, seq, &peer, gid, token, 0, silent);
                    let res = sn.send_packet(OP_DELETE_MESSAGE, seq, 0, &body).await;
                    trace_log(
                        shared,
                        &format!("TX_DELETE_360: gid={gid} tok={token} silent={silent} ok={}", res.is_ok()),
                    );
                }
            }
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.delete_message(token);
                s.push_event(CoreEvent::MessagesUpdated { chat_id });
                s.push_event(CoreEvent::ChatsUpdated);
            }
            false
        }
        Command::ForwardMessage {
            from_token,
            target_chat_id,
        } => {
            let orig = shared
                .lock()
                .ok()
                .and_then(|s| s.storage.get_message_by_token(from_token));
            let Some(orig) = orig else {
                return false;
            };
            let Some(sn) = conn.as_mut() else {
                return false;
            };
            let seq = sn.alloc_seq();
            let temp_token = now_unix_millis() * 1000 + (seq as u64);
            let now_ms = now_unix_millis() as i64;
            let opts = SendMessageOptions {
                media_type: orig.media_type,
                download_id: &orig.download_id,
                bucket: &orig.bucket,
                msg_info: &orig.msg_info,
                lat: orig.lat,
                lon: orig.lon,
                duration: orig.duration,
                flags: 0,
                ex_flags: 1 << 5, // SM_MULTI_FORWARD
                ..Default::default()
            };
            if target_chat_id.starts_with("group:") {
                let gid = target_chat_id
                    .trim_start_matches("group:")
                    .parse::<u64>()
                    .unwrap_or(0);
                let body = encode_send_group_message_with_options(active_udid, gid, seq, &orig.body, &opts);
                let _ = sn.send_packet(OP_SEND_GROUP_MSG, seq, 0, &body).await;
            } else {
                let to_number = resolve_outgoing_peer(shared, &target_chat_id);
                let body = encode_send_message_with_options(active_udid, &to_number, &orig.body, seq, &opts);
                let _ = sn.send_packet(OP_SEND_MESSAGE, seq, 0, &body).await;
            }
            if let Ok(mut s) = shared.lock() {
                let my_phone = s.status.phone_number.clone();
                let my_name = if s.status.display_name.is_empty()
                    || s.status.display_name == s.status.phone_number
                {
                    "You".to_string()
                } else {
                    s.status.display_name.clone()
                };
                let _ = s.storage.upsert_message(&MessageRecord {
                    token: temp_token,
                    seq,
                    chat_id: target_chat_id.clone(),
                    sender_id: my_phone,
                    sender_name: my_name,
                    body: orig.body,
                    media_type: orig.media_type,
                    download_id: orig.download_id,
                    bucket: orig.bucket,
                    local_path: orig.local_path,
                    timestamp: now_ms,
                    is_outgoing: true,
                    status: 0,
                    thumb_path: orig.thumb_path,
                    enc_params_hex: orig.enc_params_hex,
                    msg_info: orig.msg_info,
                    lat: orig.lat,
                    lon: orig.lon,
                    duration: orig.duration,
                    ..Default::default()
                });
                s.push_event(CoreEvent::MessagesUpdated {
                    chat_id: target_chat_id,
                });
                s.push_event(CoreEvent::ChatsUpdated);
            }
            false
        }
        Command::ToggleReaction { token, emoji } => {
            let mut reaction_ctx: Option<(String, String, bool)> = None;
            if let Ok(mut s) = shared.lock() {
                let actor = if s.status.display_name.is_empty() {
                    "You".to_string()
                } else {
                    s.status.display_name.clone()
                };
                if let Ok(Some(cid)) = s.storage.toggle_message_reaction(token, &emoji, &actor) {
                    let stored_msg = s.storage.get_message_by_token(token);
                    let sender_id = stored_msg
                        .as_ref()
                        .map(|m| m.sender_id.clone())
                        .unwrap_or_default();
                    let added = stored_msg
                        .and_then(|m| {
                            serde_json::from_str::<std::collections::BTreeMap<String, Vec<String>>>(
                                &m.reactions,
                            )
                            .ok()
                        })
                        .and_then(|map| map.get(&emoji).map(|v| v.iter().any(|x| x == &actor)))
                        .unwrap_or(true);
                    reaction_ctx = Some((cid.clone(), sender_id, added));
                    s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                }
            }
            if let (Some((cid, sender_id, added)), Some(sn)) = (reaction_ctx, conn.as_mut()) {
                let gid = if cid.starts_with("group:") {
                    cid.trim_start_matches("group:").parse::<u64>().unwrap_or(0)
                } else {
                    0
                };
                let seq = sn.alloc_seq();
                let body = encode_like_group_message(
                    active_udid,
                    &sender_id,
                    gid,
                    token,
                    seq,
                    if added { 1 } else { 0 },
                    0,
                    0,
                    &emoji,
                );
                let ok = sn
                    .send_packet(OP_LIKE_GROUP_MESSAGE, seq, 0, &body)
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!("TX_REACTION_335: gid={gid} tok={token} added={added} ok={ok}"),
                );
            }
            false
        }
        Command::PinMessage {
            chat_id,
            token,
            pinned,
        } => {
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.set_message_pinned(&chat_id, token, pinned);
                s.push_event(CoreEvent::MessagesUpdated {
                    chat_id: chat_id.clone(),
                });
                s.push_event(CoreEvent::ChatsUpdated);
            }
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let pin_info = serde_json::json!({
                    "pin": {
                        "action": if pinned { "create" } else { "delete" },
                        "token": token.to_string(),
                    }
                })
                .to_string();
                let opts = SendMessageOptions {
                    msg_info: &pin_info,
                    ex_flags: if pinned { 1 << 0 } else { 1 << 1 },
                    ..Default::default()
                };
                if chat_id.starts_with("group:") {
                    let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                    let body = encode_send_group_message_with_options(active_udid, gid, seq, "", &opts);
                    let _ = sn.send_packet(OP_SEND_GROUP_MSG, seq, 0, &body).await;
                } else {
                    let to_number = resolve_outgoing_peer(shared, &chat_id);
                    if !to_number.is_empty() {
                        let body = encode_send_message_with_options(active_udid, &to_number, "", seq, &opts);
                        let _ = sn.send_packet(OP_SEND_MESSAGE, seq, 0, &body).await;
                    }
                }
            }
            false
        }
        Command::ToggleNoteChecked { token } => {
            let mut checked_state: Option<bool> = None;
            if let Ok(mut s) = shared.lock() {
                if let Ok(Some(cid)) = s.storage.toggle_note_checked(token) {
                    checked_state = s
                        .storage
                        .get_message_by_token(token)
                        .map(|m| m.note_checked);
                    s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                }
            }
            if let (Some(checked), Some(sn)) = (checked_state, conn.as_mut()) {
                let sync_json = serde_json::json!({
                    "Action": "NoteCheck",
                    "Token": token.to_string(),
                    "Checked": checked,
                })
                .to_string();
                let (ok, enc) = send_sync_history_json(shared, sn, active_udid, &sync_json).await;
                trace_log(
                    shared,
                    &format!("TX_NOTE_CHECK_483: tok={token} checked={checked} ok={ok} enc={enc}"),
                );
            }
            false
        }
        Command::VotePoll {
            token,
            option_index,
        } => {
            let mut poll_chat_id: Option<String> = None;
            if let Ok(mut s) = shared.lock() {
                let voter = if s.status.phone_number.is_empty() {
                    "You".to_string()
                } else {
                    s.status.phone_number.clone()
                };
                if let Ok(Some(cid)) = s.storage.vote_poll(token, option_index, &voter) {
                    poll_chat_id = Some(cid.clone());
                    s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                }
            }
            if let (Some(cid), Some(sn)) = (poll_chat_id, conn.as_mut()) {
                if cid.starts_with("group:") {
                    let gid = cid.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                    if gid > 0 {
                        let seq = sn.alloc_seq();
                        let vote_info = serde_json::json!({
                            "poll_vote": {
                                "token": token.to_string(),
                                "option": option_index,
                            }
                        })
                        .to_string();
                        let opts = SendMessageOptions {
                            msg_info: &vote_info,
                            ..Default::default()
                        };
                        let body = encode_send_group_message_with_options(active_udid, gid, seq, "", &opts);
                        let ok = sn.send_packet(OP_SEND_GROUP_MSG, seq, 0, &body).await.is_ok();
                        trace_log(
                            shared,
                            &format!("TX_VOTE_POLL: gid={gid} tok={token} opt={option_index} ok={ok}"),
                        );
                    }
                }
            }
            false
        }
        Command::SendBotAction {
            chat_id,
            payload_json,
        } => {
            if let Some(sn) = conn.as_mut() {
                let pa_id = chat_id.trim_start_matches("peer:").trim_start_matches("group:");
                let seq = sn.alloc_seq();
                let body = encode_send_action_to_bot(pa_id, seq, &payload_json);
                let ok = sn.send_packet(OP_SEND_ACTION_TO_BOT, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_BOT_ACTION_515: seq={seq} ok={ok}"));
            }
            false
        }
        Command::RequestLastOnline { phones } => {
            if let Some(sn) = conn.as_mut() {
                let normalized: Vec<String> = phones
                    .into_iter()
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        let resolved = if p.ends_with('=') {
                            shared
                                .lock()
                                .ok()
                                .and_then(|s| s.storage.resolve_phone_by_mid(&p))
                                .unwrap_or(p)
                        } else {
                            p
                        };
                        if !resolved.starts_with('+')
                            && resolved.len() >= 7
                            && resolved.bytes().all(|b| b.is_ascii_digit())
                        {
                            format!("+{resolved}")
                        } else {
                            resolved
                        }
                    })
                    .collect();
                if !normalized.is_empty() {
                    let seq = sn.alloc_seq();
                    let body = encode_get_last_online(active_udid, &normalized, seq);
                    let ok = sn.send_packet(OP_GET_LAST_ONLINE, seq, 0, &body).await.is_ok();
                    trace_log(shared, &format!("TX_LAST_ONLINE_158: count={} ok={ok}", normalized.len()));
                }
            }
            false
        }
        Command::SyncMutedGroups => {
            if let Some(sn) = conn.as_mut() {
                let muted = shared
                    .lock()
                    .ok()
                    .map(|s| s.storage.list_muted_group_ids())
                    .unwrap_or_default();
                let seq = sn.alloc_seq();
                let body = encode_update_mute_groups(seq, &muted);
                let ok = sn.send_packet(OP_UPDATE_MUTE_GROUPS, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_MUTE_734: count={} ok={ok}", muted.len()));
            }
            false
        }
        Command::CreateGroup { name, members } => {
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_create_group(active_udid, &name, &members, seq);
                let ok = sn.send_packet(OP_CREATE_GROUP, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_CREATE_GROUP_97: members={} ok={ok}", members.len()));
            }
            false
        }
        Command::GroupAddMembers { group_id, members } => {
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_group_add_members(active_udid, group_id, seq, &members);
                let ok = sn.send_packet(OP_GROUP_ADD_MEMBERS, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_GROUP_ADD_204: gid={group_id} ok={ok}"));
                let seq2 = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_GET_GROUP_INFO,
                        seq2,
                        0,
                        &encode_get_group_info(active_udid, group_id, seq2),
                    )
                    .await;
            }
            if let Ok(mut s) = shared.lock() {
                let cid = format!("group:{group_id}");
                for m in &members {
                    let resolved = s.storage.resolve_display_name(m, "");
                    let _ = s.storage.upsert_participant(&ParticipantRecord {
                        chat_id: cid.clone(),
                        member_id: m.clone(),
                        phone_number: m.clone(),
                        name: resolved,
                        role: 1,
                        ..Default::default()
                    });
                }
                s.push_event(CoreEvent::ParticipantsUpdated { chat_id: cid });
                s.push_event(CoreEvent::ChatsUpdated);
            }
            false
        }
        Command::GroupRemoveMembers { group_id, members } => {
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_group_remove_members(active_udid, group_id, seq, &members);
                let ok = sn.send_packet(OP_GROUP_REMOVE_MEMBERS, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_GROUP_REMOVE_295: gid={group_id} ok={ok}"));
            }
            if let Ok(mut s) = shared.lock() {
                let cid = format!("group:{group_id}");
                for m in &members {
                    let _ = s.storage.remove_participant(&cid, m);
                }
                s.push_event(CoreEvent::ParticipantsUpdated { chat_id: cid });
                s.push_event(CoreEvent::ChatsUpdated);
            }
            false
        }
        Command::GroupLeave { group_id } => {
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_group_leave(active_udid, group_id, seq);
                let ok = sn.send_packet(OP_GROUP_LEAVE, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_GROUP_LEAVE_108: gid={group_id} ok={ok}"));
            }
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.delete_chat(&format!("group:{group_id}"));
                s.push_event(CoreEvent::ChatsUpdated);
            }
            false
        }
        Command::GroupRename { group_id, new_name } => {
            let trimmed = new_name.trim().to_string();
            if trimmed.is_empty() {
                return false;
            }
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_change_group_name(active_udid, group_id, &trimmed, seq);
                let ok = sn
                    .send_packet(OP_CHANGE_GROUP_ATTRIBUTES, seq, 0, &body)
                    .await
                    .is_ok();
                trace_log(shared, &format!("TX_GROUP_RENAME_220: gid={group_id} ok={ok}"));
            }
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.rename_chat(&format!("group:{group_id}"), &trimmed);
                s.push_event(CoreEvent::ChatsUpdated);
            }
            false
        }
        Command::SetContactBlocked {
            phone_or_id,
            blocked,
        } => {
            let blocked_list = if let Ok(mut s) = shared.lock() {
                let _ = s.storage.set_contact_blocked(&phone_or_id, blocked);
                s.push_event(CoreEvent::ChatsUpdated);
                s.storage.list_blocked_numbers()
            } else {
                Vec::new()
            };
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_update_block_list(active_udid, seq, &blocked_list);
                let ok = sn.send_packet(OP_UPDATE_BLOCK_LIST, seq, 0, &body).await.is_ok();
                trace_log(shared, &format!("TX_BLOCK_218: count={} ok={ok}", blocked_list.len()));
            }
            false
        }
        Command::SendTyping { chat_id, active } => {
            let hide_typing = shared
                .lock()
                .map(|s| s.storage.get_meta_bool("morphe_hide_typing", false))
                .unwrap_or(false);
            if hide_typing {
                return false;
            }
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                if chat_id.starts_with("group:") {
                    let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                    let body = encode_group_user_is_typing(gid, active_udid, active);
                    let _ = sn.send_packet(OP_GROUP_USER_IS_TYPING, seq, 0, &body).await;
                } else {
                    let peer = chat_id.trim_start_matches("peer:");
                    let body = encode_user_is_typing(active_udid, peer, active);
                    let _ = sn.send_packet(OP_USER_IS_TYPING, seq, 0, &body).await;
                }
            }
            false
        }
        Command::RequestGroupInfo { group_id } => {
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_get_group_info(active_udid, group_id, seq);
                let _ = sn.send_packet(OP_GET_GROUP_INFO, seq, 0, &body).await;
            }
            false
        }
        Command::RequestUsersDetails { user_ids, input_type } => {
            if let Some(sn) = conn.as_mut() {
                let seq = sn.alloc_seq();
                let body = encode_get_users_details_v2(active_udid, &user_ids, input_type, seq);
                let _ = sn.send_packet(OP_GET_USERS_DETAILS_V2, seq, 0, &body).await;
            }
            false
        }
        Command::SyncAll => {
            if let Some(sn) = conn.as_mut() {
                if let Ok(mut s) = shared.lock() {
                    s.push_event(CoreEvent::SyncProgress {
                        stage: "Syncing groups and contacts...".into(),
                        percent: 25,
                    });
                }
                let seq1 = sn.alloc_seq();
                let r1 = sn.send_packet(OP_RECOVER_GROUPS, seq1, 0, &encode_recover_groups(active_udid)).await;
                let seq2 = sn.alloc_seq();
                let r2 = sn.send_packet(OP_RECOVER_GROUP_CHATS, seq2, 0, &encode_recover_group_chats(active_udid)).await;
                let seq3 = sn.alloc_seq();
                let r3 = sn.send_packet(OP_RECOVER_PUBLIC_ACCOUNTS, seq3, 0, &encode_recover_public_accounts(active_udid)).await;
                let (r5, enc5) = start_sync_history_clean(shared, sn, active_udid).await;
                trace_log(
                    shared,
                    &format!(
                        "TX_SYNC: 184={} 449={} 451={} 483={} enc={}",
                        r1.is_ok(),
                        r2.is_ok(),
                        r3.is_ok(),
                        r5,
                        enc5
                    ),
                );
                // Request detailed member info for all known groups
                let group_ids: Vec<u64> = shared
                    .lock()
                    .ok()
                    .and_then(|s| s.storage.list_chats().ok())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|c| c.is_group && c.group_id > 0)
                    .map(|c| c.group_id)
                    .collect();
                for gid in group_ids {
                    let seq = sn.alloc_seq();
                    let _ = sn.send_packet(OP_GET_GROUP_INFO, seq, 0, &encode_get_group_info(active_udid, gid, seq)).await;
                }
                trigger_business_app_enrichment(shared, sn, active_udid).await;
            }
            false
        }
        Command::MarkChatRead { chat_id } => {
            let (last_tok, hide_read_receipts) = if let Ok(mut s) = shared.lock() {
                let _ = s.storage.mark_chat_read(&chat_id);
                s.push_event(CoreEvent::ChatsUpdated);
                let tok = s.storage.get_last_message_token(&chat_id).unwrap_or(0);
                let hide = s.storage.get_meta_bool("morphe_hide_read_receipts", false);
                (tok, hide)
            } else {
                (0, false)
            };
            if last_tok > 0 && !hide_read_receipts {
                if let Some(sn) = conn.as_mut() {
                    let seq = sn.alloc_seq();
                    if chat_id.starts_with("group:") {
                        let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                        if gid > 0 {
                            let body = encode_sync_group(active_udid, gid, 0, last_tok, seq);
                            let _ = sn.send_packet(OP_SYNC_GROUP, seq, 0, &body).await;
                        }
                    } else {
                        let peer = resolve_outgoing_peer(shared, &chat_id);
                        if !peer.is_empty() {
                            let body = encode_sync_conversation(active_udid, &peer, last_tok, 0, seq);
                            let _ = sn.send_packet(OP_SYNC_CONVERSATION, seq, 0, &body).await;
                        }
                    }
                }
            }
            false
        }
        Command::DownloadMedia {
            download_id,
            bucket,
            is_photo,
        } => {
            if download_id.is_empty() {
                return false;
            }
            let (media_dir, udid_hex_local, my_phone, media_meta_ex) = shared
                .lock()
                .ok()
                .map(|s| {
                    let meta = s.storage.get_message_media_meta_ex(&download_id);
                    (
                        s.media_dir.clone(),
                        hex::encode(*active_udid),
                        s.status.phone_number.clone(),
                        meta,
                    )
                })
                .unwrap_or_default();
            let _ = std::fs::create_dir_all(&media_dir);
            let (media_type, enc_params_hex, chat_type) =
                media_meta_ex.unwrap_or((if is_photo { 1 } else { 0 }, String::new(), 0));
            let safe_name: String = download_id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            for ext in ["jpg", "png", "webp", "mp4", "m4a", "gif", "bin"] {
                let candidate = media_dir.join(format!("{safe_name}.{ext}"));
                if candidate.exists() {
                    let p_str = candidate.to_string_lossy().into_owned();
                    let is_avatar = download_id.starts_with("0-03-")
                        || download_id.starts_with("0-04-")
                        || download_id.starts_with("0-05-");
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.update_media_local_path(&download_id, &p_str);
                        if !download_id.is_empty() && s.status.avatar_download_id == download_id {
                            s.status.avatar_local_path = p_str.clone();
                        }
                        s.push_event(CoreEvent::MediaDownloaded {
                            download_id,
                            local_path: p_str,
                        });
                        if is_avatar {
                            s.push_event(CoreEvent::ChatsUpdated);
                        }
                    }
                    return false;
                }
            }
            // Pure numeric IDs (e.g. `186743626283790857`) are legacy ObjectIDs that must be
            // resolved to real `0-02-...` DownloadIDs via `CGetDownloadDetailsMsg` (OP 528).
            if download_id.len() >= 10 && download_id.bytes().all(|b| b.is_ascii_digit()) {
                if let (Ok(obj_id), Some(sn)) = (download_id.parse::<u64>(), conn.as_mut()) {
                    let seq = sn.alloc_seq();
                    let group_type = match chat_type {
                        1 => 1,
                        2 => 2,
                        4 => 5,
                        _ => 0,
                    };
                    let body = encode_get_download_details(
                        seq,
                        &[MediaObjectRequest {
                            object_id: obj_id,
                            media_type: media_type.max(1),
                            group_type,
                        }],
                    );
                    let ok = sn
                        .send_packet(OP_GET_DOWNLOAD_DETAILS, seq, 0, &body)
                        .await
                        .is_ok();
                    trace_log(
                        shared,
                        &format!("TX 528: obj={obj_id} mt={media_type} gt={group_type} ok={ok}"),
                    );
                    if ok {
                        return false;
                    }
                }
            }
            // Deduplicate and spawn HTTP download in background so SN recv/KeepAlive/reconnect NEVER stall.
            let should_spawn = shared
                .lock()
                .ok()
                .map(|mut s| s.in_flight_downloads.insert(download_id.clone()))
                .unwrap_or(false);
            if !should_spawn {
                return false;
            }
            let dl_seq = conn.as_mut().map(|c| c.alloc_seq()).unwrap_or(1);
            let shared_bg = Arc::clone(shared);
            let web_bg = web.clone();
            let sem_bg = Arc::clone(dl_sem);
            tokio::spawn(async move {
                let _permit = sem_bg.acquire_owned().await.ok();
                let bucket_opt = if bucket.is_empty() {
                    None
                } else {
                    Some(bucket.as_str())
                };
                match web_bg
                    .download_viber_media(
                        &download_id,
                        &udid_hex_local,
                        &my_phone,
                        current_system_type(),
                        dl_seq,
                        media_type,
                        bucket_opt,
                        is_photo,
                    )
                    .await
                {
                    Ok(raw_bytes) => {
                        let final_bytes = if is_known_media_magic(&raw_bytes) {
                            raw_bytes
                        } else if let Some((key, tag)) = parse_enc_params_hex(&enc_params_hex) {
                            match decrypt_viber_file(&key, &raw_bytes, &tag) {
                                Ok(pt) => pt,
                                Err(_) if tag.iter().all(|&b| b == 0) => {
                                    let legacy_pt =
                                        decrypt_viber_file_legacy_zero_tag(&key, &raw_bytes);
                                    if is_known_media_magic(&legacy_pt) {
                                        trace_log(
                                            &shared_bg,
                                            &format!(
                                                "WARN_LEGACY_ZERO_TAG_MEDIA: dl={download_id}"
                                            ),
                                        );
                                        legacy_pt
                                    } else {
                                        trace_log(
                                            &shared_bg,
                                            &format!(
                                                "ERR_MEDIA_MAC_FAILED: dl={download_id} zero_tag_non_media"
                                            ),
                                        );
                                        if let Ok(mut s) = shared_bg.lock() {
                                            s.in_flight_downloads.remove(&download_id);
                                            s.push_event(CoreEvent::MediaDownloadFailed {
                                                download_id: download_id.clone(),
                                            });
                                        }
                                        return;
                                    }
                                }
                                Err(e) => {
                                    trace_log(
                                        &shared_bg,
                                        &format!("ERR_MEDIA_MAC_FAILED: dl={download_id} err={e}"),
                                    );
                                    if let Ok(mut s) = shared_bg.lock() {
                                        s.in_flight_downloads.remove(&download_id);
                                        s.push_event(CoreEvent::MediaDownloadFailed {
                                            download_id: download_id.clone(),
                                        });
                                    }
                                    return;
                                }
                            }
                        } else {
                            raw_bytes
                        };
                        let ext = detect_media_extension(&final_bytes, media_type, is_photo);
                        let target_path = media_dir.join(format!("{safe_name}.{ext}"));
                        if std::fs::write(&target_path, &final_bytes).is_ok() {
                            let p_str = target_path.to_string_lossy().into_owned();
                            let is_avatar = download_id.starts_with("0-03-")
                                || download_id.starts_with("0-04-")
                                || download_id.starts_with("0-05-");
                            if let Ok(mut s) = shared_bg.lock() {
                                let _ = s.storage.update_media_local_path(&download_id, &p_str);
                                if !download_id.is_empty() && s.status.avatar_download_id == download_id {
                                    s.status.avatar_local_path = p_str.clone();
                                }
                                s.push_event(CoreEvent::MediaDownloaded {
                                    download_id: download_id.clone(),
                                    local_path: p_str,
                                });
                                if is_avatar {
                                    s.push_event(CoreEvent::ChatsUpdated);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        trace_log(&shared_bg, &format!("MEDIA_DL_ERR: mt={media_type} err={e}"));
                        if let Ok(mut s) = shared_bg.lock() {
                            s.push_event(CoreEvent::MediaDownloadFailed {
                                download_id: download_id.clone(),
                            });
                        }
                    }
                }
                if let Ok(mut s) = shared_bg.lock() {
                    s.in_flight_downloads.remove(&download_id);
                }
            });
            false
        }
        Command::SetChatArchived { chat_id, archived } => {
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.set_chat_archived(&chat_id, archived);
                s.push_event(CoreEvent::ChatsUpdated);
            }
            if let Some(sn) = conn.as_mut() {
                let sync_json = serde_json::json!({
                    "Action": "ChatArchive",
                    "ChatId": chat_id,
                    "Archived": archived,
                })
                .to_string();
                let (ok, enc) = send_sync_history_json(shared, sn, active_udid, &sync_json).await;
                trace_log(
                    shared,
                    &format!("TX_CHAT_ARCHIVE_483: archived={archived} ok={ok} enc={enc}"),
                );
            }
            false
        }
        Command::ClearChatHistory { chat_id } => {
            let last_tok = if let Ok(mut s) = shared.lock() {
                let tok = s.storage.get_last_message_token(&chat_id).unwrap_or(0);
                let _ = s.storage.clear_chat_history(&chat_id);
                s.push_event(CoreEvent::MessagesUpdated {
                    chat_id: chat_id.clone(),
                });
                s.push_event(CoreEvent::ChatsUpdated);
                tok
            } else {
                0
            };
            if let Some(sn) = conn.as_mut() {
                if last_tok > 0 {
                    let seq = sn.alloc_seq();
                    if chat_id.starts_with("group:") {
                        let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                        if gid > 0 {
                            let body = encode_sync_group(active_udid, gid, 1 << 2, last_tok, seq);
                            let _ = sn.send_packet(OP_SYNC_GROUP, seq, 0, &body).await;
                        }
                    } else {
                        let peer = resolve_outgoing_peer(shared, &chat_id);
                        if !peer.is_empty() {
                            let body = encode_sync_conversation(active_udid, &peer, last_tok, 1 << 2, seq);
                            let _ = sn.send_packet(OP_SYNC_CONVERSATION, seq, 0, &body).await;
                        }
                    }
                }
                let sync_json = serde_json::json!({
                    "Action": "ClearChat",
                    "ChatId": chat_id,
                    "LastToken": last_tok.to_string(),
                })
                .to_string();
                let _ = send_sync_history_json(shared, sn, active_udid, &sync_json).await;
            }
            false
        }
        Command::DeleteChat { chat_id } => {
            let last_tok = if let Ok(mut s) = shared.lock() {
                let tok = s.storage.get_last_message_token(&chat_id).unwrap_or(0);
                let _ = s.storage.delete_chat(&chat_id);
                s.push_event(CoreEvent::ChatsUpdated);
                tok
            } else {
                0
            };
            if let Some(sn) = conn.as_mut() {
                if last_tok > 0 {
                    let seq = sn.alloc_seq();
                    if chat_id.starts_with("group:") {
                        let gid = chat_id.trim_start_matches("group:").parse::<u64>().unwrap_or(0);
                        if gid > 0 {
                            let body = encode_sync_group(active_udid, gid, 1 << 2, last_tok, seq);
                            let _ = sn.send_packet(OP_SYNC_GROUP, seq, 0, &body).await;
                        }
                    } else {
                        let peer = resolve_outgoing_peer(shared, &chat_id);
                        if !peer.is_empty() {
                            let body = encode_sync_conversation(active_udid, &peer, last_tok, 1 << 2, seq);
                            let _ = sn.send_packet(OP_SYNC_CONVERSATION, seq, 0, &body).await;
                        }
                    }
                }
                let sync_json = serde_json::json!({
                    "Action": "DeleteChat",
                    "ChatId": chat_id,
                    "LastToken": last_tok.to_string(),
                })
                .to_string();
                let _ = send_sync_history_json(shared, sn, active_udid, &sync_json).await;
            }
            false
        }
        Command::Logout => {
            *conn = None;
            *pending_qr = None;
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.clear_account();
                s.e2ee = E2eeState::default();
                let path = s.e2ee_path.clone();
                s.e2ee.save(&path);
                s.status.activated = false;
                s.status.phone_number.clear();
                s.status.member_id.clear();
                s.status.display_name.clear();
                s.status.qr_uri.clear();
                s.set_state("logged_out", false, "");
            }
            false
        }
        Command::Shutdown => false,
    }
}

/// Processes one incoming SN packet.
/// Returns `Some(IncomingAction)` when the connection must reconnect or reset session.
async fn handle_incoming_packet(
    shared: &Arc<Mutex<SharedState>>,
    web: &WebApiClient,
    sn: &mut SnConnection,
    active_udid: &[u8; 20],
    pending_qr: &mut Option<(QrKeyPair, [u8; 20], String)>,
    hdr: &crate::codec::PacketHeader,
    body: &[u8],
) -> Option<IncomingAction> {
    let opcode = hdr.opcode;
    trace_log(
        shared,
        &format!(
            "RX op={opcode} len={} cid={} src=0x{:x} seq={} flags={}",
            body.len(),
            hdr.cid,
            hdr.magic,
            hdr.seq,
            hdr.flags
        ),
    );
    match opcode {
        OP_KEEP_ALIVE_REPLY => None,

        // Secondary QR activation code pushed by phone scan!
        OP_SECURE_ACTIVATION_CODE_RECEIVE => {
            let msg = match SecureActivationCodeReceiveMsg::decode(body) {
                Ok(m) => m,
                Err(e) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state("error", false, &format!("QR decode error: {e}"));
                    }
                    return None;
                }
            };
            // Immediately ACK with opcode 297
            let ack_seq = sn.alloc_seq();
            let _ = sn
                .send_packet(
                    OP_SECURE_ACTIVATION_CODE_ACK,
                    ack_seq,
                    0,
                    &encode_activation_code_ack(msg.token),
                )
                .await;

            let Some((qr_keys, qr_udid, qr_udid_hex)) = pending_qr.take() else {
                return None;
            };

            // Decrypt activation code using X25519 -> SHA256 -> HMAC-SHA256 -> Salsa20("hTWZKT3E")
            let activation_code = if !msg.encrypted_blob.is_empty() {
                match qr_keys.decrypt_activation_blob(&msg.encrypted_blob) {
                    Ok(plain) => String::from_utf8_lossy(&plain)
                        .trim_end_matches('\0')
                        .trim()
                        .to_string(),
                    Err(e) => {
                        if let Ok(mut s) = shared.lock() {
                            s.set_state("error", false, &format!("QR decrypt failed: {e}"));
                        }
                        return None;
                    }
                }
            } else {
                msg.plain_code.clone()
            };

            if let Ok(mut s) = shared.lock() {
                s.set_state("activating", true, "");
            }

            // Step 1 (LWRegistrationState): RegisterUser with country_code + local phone_number + UDID
            let clean_cc = msg.country_code.trim().trim_start_matches('+');
            let local_phone = if !msg.phone_number.trim().is_empty() {
                msg.phone_number.trim().to_string()
            } else {
                msg.extra_str
                    .trim()
                    .trim_start_matches('+')
                    .strip_prefix(clean_cc)
                    .unwrap_or_else(|| msg.extra_str.trim().trim_start_matches('+'))
                    .to_string()
            };

            match web.register_user(&qr_udid_hex, clean_cc, &local_phone).await {
                Ok(reg) if reg.status == 1 || reg.status == 0 => {}
                Ok(reg) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state(
                            "error",
                            false,
                            &format!("RegisterUser status {}: {}", reg.status, reg.error_message),
                        );
                    }
                    return None;
                }
                Err(e) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state("error", false, &format!("RegisterUser failed: {e}"));
                    }
                    return None;
                }
            }

            // Step 2 (LWActivationState): ActivateUser with UDID + decrypted activation code
            match web.activate_user(&qr_udid_hex, &activation_code).await {
                Ok(act) if (act.status == 1 || act.status == 0) && !act.device_key_hex.is_empty() => {
                    match decode_device_key_hex(&act.device_key_hex) {
                        Ok(real_key) => {
                            let phone = if !act.phone_number.is_empty() {
                                act.phone_number.clone()
                            } else if !msg.extra_str.is_empty() {
                                msg.extra_str.clone()
                            } else {
                                format!("{clean_cc}{local_phone}")
                            };
                            let acc = AccountState {
                                udid_hex: qr_udid_hex,
                                device_key_hex: act.device_key_hex,
                                phone_number: phone.clone(),
                                member_id: act.member_id.clone(),
                                encrypted_member_id: String::new(),
                                display_name: phone.clone(),
                                activated: true,
                                ..Default::default()
                            };
                            if let Ok(mut s) = shared.lock() {
                                let _ = s.storage.save_account(&acc);
                                // Persist QR private key so RX 291 (CSecureSecretSyncIndMsg) can decrypt
                                // the account's 32-byte E2EE identity private key on authenticated reconnect.
                                s.e2ee.pending_qr_priv_hex = Some(hex::encode(qr_keys.secret_bytes()));
                                let path = s.e2ee_path.clone();
                                s.e2ee.save(&path);
                                s.status.phone_number = phone;
                                s.status.member_id = act.member_id;
                                s.status.activated = true;
                            }
                            return Some(IncomingAction::ReconnectActivated(qr_udid, real_key));
                        }
                        Err(e) => {
                            if let Ok(mut s) = shared.lock() {
                                s.set_state("error", false, &format!("Bad DeviceKey: {e}"));
                            }
                        }
                    }
                }
                Ok(act) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state(
                            "error",
                            false,
                            &format!("ActivateUser status {}: {}", act.status, act.error_message),
                        );
                    }
                }
                Err(e) => {
                    if let Ok(mut s) = shared.lock() {
                        s.set_state("error", false, &format!("ActivateUser failed: {e}"));
                    }
                }
            }
            None
        }

        // SendMessageReply (74) — reply for both OP 73 (1:1) and OP 99 (group / My Notes)
        // Enum verified in Viber.exe (0x4dc9588): NOT_REG = 0, OK = 1, TIMEOUT = 2, ..., E2EE = 8/9
        OP_SEND_MESSAGE_REPLY => {
            if let Ok(rep) = SendMessageReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 74: seq={} token={} status={}",
                        rep.seq, rep.message_token, rep.status
                    ),
                );
                if let Ok(mut s) = shared.lock() {
                    if rep.status == 1 && rep.message_token > 0 {
                        let _ = s.storage.update_message_token_by_seq(rep.seq, rep.message_token);
                        if let Some(cid) = s.storage.find_chat_id_by_message_token(rep.message_token) {
                            s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                        }
                        s.push_event(CoreEvent::ChatsUpdated);
                    } else {
                        if let Ok(Some(cid)) = s.storage.mark_message_failed_by_seq(rep.seq) {
                            s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                            s.push_event(CoreEvent::ChatsUpdated);
                        }
                        if rep.status == 8 || rep.status == 9 {
                            s.push_event(CoreEvent::Error {
                                message: format!(
                                    "E2EE session sync required (status {}); retry or resync keys",
                                    rep.status
                                ),
                            });
                        } else {
                            let reason = match rep.status {
                                0 => "NOT_REG",
                                2 => "TIMEOUT",
                                3 => "INVALID_TEXT",
                                4 => "THUMBNAIL_SIZE_TOO_BIG",
                                5 => "TEXT_SIZE_TOO_BIG",
                                6 => "LARGE_THUMBNAIL_SIZE_TOO_BIG",
                                _ => "REJECTED",
                            };
                            s.push_event(CoreEvent::Error {
                                message: format!("Send rejected by Viber ({reason}, status {})", rep.status),
                            });
                        }
                    }
                }
            }
            None
        }

        // 1:1 Message Received (75)
        OP_MESSAGE_RECEIVED => {
            if let Ok(msg) = MessageReceivedMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 75: tok={} mt={} flags=0x{:x} text_len={} info_len={} svc={}",
                        msg.message_token,
                        msg.media_type,
                        msg.flags,
                        msg.text.len(),
                        msg.msg_info.len(),
                        !msg.service_name.is_empty()
                    ),
                );
                let ack_seq = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_MESSAGE_RECEIVED_ACK,
                        ack_seq,
                        0,
                        &encode_message_received_ack(msg.message_token),
                    )
                    .await;

                let ts = if msg.server_time > 0 {
                    msg.server_time as i64
                } else if msg.time_sent > 0 {
                    msg.time_sent as i64
                } else {
                    now_unix_millis() as i64
                };

                if let Ok(mut s) = shared.lock() {
                    let chat_id = s
                        .storage
                        .resolve_peer_chat_id(&msg.origin_phone_number, &msg.peer_emid);
                    let my_phone = s.status.phone_number.clone();
                    let my_mid = s.status.member_id.clone();
                    let is_outgoing = same_phone_str(&msg.origin_phone_number, &my_phone)
                        || (!my_mid.is_empty()
                            && (msg.origin_phone_number == my_mid || msg.peer_emid == my_mid));
                    if !is_outgoing
                        && !msg.client_name.is_empty()
                        && !crate::storage::is_business_peer_id(&msg.origin_phone_number)
                    {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: msg.origin_phone_number.clone(),
                            phone_number: msg.origin_phone_number.clone(),
                            member_id: msg.peer_emid.clone(),
                            name: msg.client_name.clone(),
                            ..Default::default()
                        });
                    }
                    let peer_name = s
                        .storage
                        .resolve_display_name(&msg.origin_phone_number, &msg.client_name);
                    let display_name = if is_outgoing {
                        "You".to_string()
                    } else {
                        peer_name.clone()
                    };
                    let mut thumb_path = String::new();
                    if !msg.thumbnail.is_empty() {
                        let _ = std::fs::create_dir_all(&s.media_dir);
                        let tp = s.media_dir.join(format!("thumb_{}.jpg", msg.message_token));
                        if std::fs::write(&tp, &msg.thumbnail).is_ok() {
                            thumb_path = tp.to_string_lossy().into_owned();
                        }
                    }
                    let _ = s.storage.upsert_chat(&ChatRecord {
                        id: chat_id.clone(),
                        is_group: false,
                        group_id: 0,
                        peer_number: msg.origin_phone_number.clone(),
                        name: if is_outgoing {
                            String::new()
                        } else {
                            peer_name
                        },
                        last_message_time: ts,
                        member_count: 2,
                        chat_type: 0,
                        ..Default::default()
                    });
                    let preview = crate::storage::message_preview_text(
                        msg.media_type,
                        &msg.text,
                        &msg.msg_info,
                    );
                    let was_inserted = s
                        .storage
                        .upsert_message(&MessageRecord {
                            token: msg.message_token,
                            seq: msg.message_seq,
                            chat_id: chat_id.clone(),
                            sender_id: msg.origin_phone_number,
                            sender_name: display_name.clone(),
                            body: msg.text,
                            media_type: msg.media_type,
                            download_id: msg.download_id,
                            bucket: msg.bucket_name,
                            timestamp: ts,
                            is_outgoing,
                            status: 2,
                            thumb_path,
                            msg_info: msg.msg_info,
                            lat: msg.lat,
                            lon: msg.lon,
                            duration: msg.duration,
                            ..Default::default()
                        })
                        .unwrap_or(false);
                    if s.should_notify_incoming(was_inserted, is_outgoing, ts) {
                        s.push_event(CoreEvent::IncomingMessageNotification {
                            chat_id: chat_id.clone(),
                            sender_name: display_name,
                            preview,
                        });
                    }
                    s.push_event(CoreEvent::MessagesUpdated { chat_id });
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            } else {
                trace_log(shared, &format!("DECODE 75: err len={}", body.len()));
            }
            None
        }

        // Group Message Received (101)
        OP_GROUP_MESSAGE_RECEIVED => {
            if let Ok(msg) = GroupMessageReceivedMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_MESSAGE_RECEIVED_ACK,
                        ack_seq,
                        0,
                        &encode_message_received_ack(msg.message_token),
                    )
                    .await;

                let chat_id = format!("group:{}", msg.group_id);
                let ts = if msg.server_time > 0 {
                    msg.server_time as i64
                } else if msg.time_sent > 0 {
                    msg.time_sent as i64
                } else {
                    now_unix_millis() as i64
                };

                if let Ok(mut s) = shared.lock() {
                    let my_phone = s.status.phone_number.clone();
                    let my_mid = s.status.member_id.clone();
                    let existing_chat_type = s.storage.get_chat_type(&chat_id);
                    let is_my_notes = existing_chat_type == Some(4)
                        || msg.msg_info.contains("\"checkedToken\"")
                        || msg.group_name.eq_ignore_ascii_case("My Notes");
                    let is_self_sender = same_phone_str(&msg.origin_phone_number, &my_phone)
                        || (!my_mid.is_empty() && msg.origin_phone_number == my_mid);
                    let is_outgoing = is_my_notes || is_self_sender;

                    if !is_outgoing && !msg.client_name.is_empty() && !msg.origin_phone_number.is_empty() {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: msg.origin_phone_number.clone(),
                            phone_number: msg.origin_phone_number.clone(),
                            name: msg.client_name.clone(),
                            ..Default::default()
                        });
                    }
                    let sender_name = if is_outgoing {
                        "You".to_string()
                    } else {
                        s.storage
                            .resolve_display_name(&msg.origin_phone_number, &msg.client_name)
                    };
                    let mut thumb_path = String::new();
                    if !msg.thumbnail.is_empty() {
                        let _ = std::fs::create_dir_all(&s.media_dir);
                        let tp = s.media_dir.join(format!("thumb_{}.jpg", msg.message_token));
                        if std::fs::write(&tp, &msg.thumbnail).is_ok() {
                            thumb_path = tp.to_string_lossy().into_owned();
                        }
                    }
                    let group_title = msg.group_name.clone();
                    let _ = s.storage.upsert_chat(&ChatRecord {
                        id: chat_id.clone(),
                        is_group: true,
                        group_id: msg.group_id,
                        name: if is_my_notes {
                            "My Notes".to_string()
                        } else {
                            msg.group_name
                        },
                        last_message_time: ts,
                        chat_type: if is_my_notes { 4 } else { 1 },
                        ..Default::default()
                    });
                    if !is_my_notes && !msg.origin_phone_number.is_empty() {
                        let _ = s.storage.upsert_participant(&ParticipantRecord {
                            chat_id: chat_id.clone(),
                            member_id: msg.origin_phone_number.clone(),
                            phone_number: msg.origin_phone_number.clone(),
                            name: sender_name.clone(),
                            role: 0,
                            ..Default::default()
                        });
                    }
                    let preview = crate::storage::message_preview_text(
                        msg.media_type,
                        &msg.text,
                        &msg.msg_info,
                    );
                    let notif_sender = if !group_title.is_empty() {
                        format!("{group_title} · {sender_name}")
                    } else {
                        sender_name.clone()
                    };
                    let was_inserted = s
                        .storage
                        .upsert_message(&MessageRecord {
                            token: msg.message_token,
                            seq: msg.message_seq,
                            chat_id: chat_id.clone(),
                            sender_id: msg.origin_phone_number,
                            sender_name,
                            body: msg.text,
                            media_type: msg.media_type,
                            download_id: msg.download_id,
                            bucket: msg.bucket_name,
                            timestamp: ts,
                            is_outgoing,
                            status: 2,
                            thumb_path,
                            msg_info: msg.msg_info,
                            lat: msg.lat,
                            lon: msg.lon,
                            duration: msg.duration,
                            ..Default::default()
                        })
                        .unwrap_or(false);
                    if s.should_notify_incoming(was_inserted, is_outgoing, ts) {
                        s.push_event(CoreEvent::IncomingMessageNotification {
                            chat_id: chat_id.clone(),
                            sender_name: notif_sender,
                            preview,
                        });
                    }
                    s.push_event(CoreEvent::MessagesUpdated { chat_id });
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            } else {
                trace_log(shared, &format!("DECODE 101: err len={}", body.len()));
            }
            None
        }

        // Message Delivered / Seen (85)
        OP_MESSAGE_DELIVERED => {
            if let Ok(msg) = MessageDeliveredMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_MESSAGE_DELIVERED_ACK,
                        ack_seq,
                        0,
                        &encode_message_delivered_ack(msg.message_token),
                    )
                    .await;
                let next_status = if (msg.flags & 1) != 0 || msg.flags >= 2 { 3 } else { 2 };
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.update_message_status(msg.message_token, next_status);
                    if let Some(cid) = s.storage.find_chat_id_by_message_token(msg.message_token) {
                        s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                    }
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            } else {
                trace_log(shared, &format!("DECODE 85: err len={}", body.len()));
            }
            None
        }

        // ConversationSynched (166) -> ACK with OP 165 (CConversationSynchedAckMsg) & mark read
        OP_CONVERSATION_SYNCHED => {
            if let Ok(cs) = ConversationSynchedMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack = encode_conversation_synched_ack(
                    active_udid,
                    &cs.peer_number,
                    cs.last_message_token,
                    cs.flags,
                );
                let ack_ok = sn
                    .send_packet(OP_CONVERSATION_SYNCHED_ACK, ack_seq, 0, &ack)
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 166: tok={} flags={} -> TX 165 ok={ack_ok}",
                        cs.last_message_token, cs.flags
                    ),
                );
                if !cs.peer_number.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        let chat_id = s.storage.resolve_peer_chat_id(&cs.peer_number, "");
                        let _ = s
                            .storage
                            .mark_chat_messages_seen(&chat_id, cs.last_message_token);
                        let _ = s.storage.mark_chat_read(&chat_id);
                        s.push_event(CoreEvent::MessagesUpdated { chat_id });
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 166: err len={}", body.len()));
            }
            None
        }

        // DeleteMessageReply (361) & DeletedMessage (362)
        OP_DELETE_MESSAGE_REPLY => {
            if let Ok(rep) = DeleteMessageReplyMsg::decode(body) {
                trace_log(shared, &format!("DECODE 361: seq={} status={}", rep.seq, rep.status));
            }
            None
        }
        OP_DELETED_MESSAGE => {
            if let Ok(del) = DeletedMessageMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_DELETED_MESSAGE_ACK,
                        ack_seq,
                        0,
                        &encode_deleted_message_ack(active_udid, del.message_token),
                    )
                    .await;
                if let Ok(mut s) = shared.lock() {
                    let keep_deleted = s.storage.get_meta_bool("morphe_keep_deleted", true);
                    let res = if keep_deleted {
                        s.storage.mark_message_deleted_remotely(del.message_token)
                    } else {
                        s.storage.delete_message(del.message_token)
                    };
                    if let Ok(Some(cid)) = res {
                        s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 362: err len={}", body.len()));
            }
            None
        }

        // GetLastOnlineReply (159)
        OP_GET_LAST_ONLINE_REPLY => {
            if let Ok(rep) = GetLastOnlineReplyMsg::decode(body) {
                let online_count = rep.entries.iter().filter(|e| e.is_online).count();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 159: entries={} online={} status={}",
                        rep.entries.len(),
                        online_count,
                        rep.status
                    ),
                );
                if let Ok(mut s) = shared.lock() {
                    for e in rep.entries {
                        s.push_event(CoreEvent::LastOnlineUpdated {
                            phone: e.phone,
                            is_online: e.is_online,
                            last_online_ms: e.last_online_ms,
                        });
                    }
                }
            }
            None
        }

        // CreateGroupReply (98)
        OP_CREATE_GROUP_REPLY => {
            if let Ok(rep) = CreateGroupReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!("DECODE 98: gid={} status={}", rep.group_id, rep.status),
                );
                if rep.group_id > 0 {
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: format!("group:{}", rep.group_id),
                            is_group: true,
                            group_id: rep.group_id,
                            name: format!("Group #{}", rep.group_id),
                            last_message_time: now_unix_millis() as i64,
                            chat_type: 1,
                            ..Default::default()
                        });
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                    let seq = sn.alloc_seq();
                    let _ = sn
                        .send_packet(
                            OP_GET_GROUP_INFO,
                            seq,
                            0,
                            &encode_get_group_info(active_udid, rep.group_id, seq),
                        )
                        .await;
                }
            }
            None
        }

        // RecoverGroupsReply (185)
        OP_RECOVER_GROUPS_REPLY => {
            if let Ok(rep) = RecoverGroupsReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 185: status={} groups={} users={}",
                        rep.status,
                        rep.groups.len(),
                        rep.users.len()
                    ),
                );
                let mut group_ids_to_fetch = Vec::new();
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.begin_transaction();
                    for u in &rep.users {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: u.phone_number.clone(),
                            phone_number: u.phone_number.clone(),
                            member_id: String::new(),
                            name: u.client_name.clone(),
                            avatar_download_id: u.download_id.clone(),
                            ..Default::default()
                        });
                    }
                    for g in &rep.groups {
                        let chat_id = format!("group:{}", g.group_id);
                        group_ids_to_fetch.push(g.group_id);
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: chat_id.clone(),
                            is_group: true,
                            group_id: g.group_id,
                            name: g.group_name.clone(),
                            avatar_download_id: g.icon_download_id.clone(),
                            member_count: g.members.len() as i64,
                            chat_type: 1,
                            ..Default::default()
                        });
                        for member_phone in &g.members {
                            let resolved = s.storage.resolve_display_name(member_phone, "");
                            let _ = s.storage.upsert_participant(&ParticipantRecord {
                                chat_id: chat_id.clone(),
                                member_id: member_phone.clone(),
                                phone_number: member_phone.clone(),
                                name: resolved,
                                role: 0,
                                avatar_download_id: String::new(),
                                avatar_local_path: String::new(),
                            });
                        }
                    }
                    let _ = s.storage.commit_transaction();
                    s.push_event(CoreEvent::ChatsUpdated);
                }
                for gid in group_ids_to_fetch {
                    let seq = sn.alloc_seq();
                    let _ = sn
                        .send_packet(
                            OP_GET_GROUP_INFO,
                            seq,
                            0,
                            &encode_get_group_info(active_udid, gid, seq),
                        )
                        .await;
                }
            }
            None
        }

        // RecoverGroupChatsReply (450)
        OP_RECOVER_GROUP_CHATS_REPLY => {
            if let Ok(rep) = RecoverGroupChatsReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 450: status={} last={} groups={} users={}",
                        rep.status,
                        rep.last,
                        rep.groups.len(),
                        rep.users.len()
                    ),
                );
                let mut group_ids_to_fetch = Vec::new();
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.begin_transaction();
                    for (mid, u) in &rep.users {
                        let cid = if !u.phone_number.is_empty() {
                            u.phone_number.clone()
                        } else {
                            mid.clone()
                        };
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: cid,
                            phone_number: u.phone_number.clone(),
                            member_id: mid.clone(),
                            name: u.client_name.clone(),
                            avatar_download_id: u.download_id.clone(),
                            ..Default::default()
                        });
                    }
                    for g in &rep.groups {
                        let chat_id = format!("group:{}", g.group_id);
                        group_ids_to_fetch.push(g.group_id);
                        let gname = if !g.group_name.is_empty() {
                            g.group_name.clone()
                        } else {
                            format!("Group #{}", g.group_id)
                        };
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: chat_id.clone(),
                            is_group: true,
                            group_id: g.group_id,
                            name: gname,
                            avatar_download_id: g.icon_download_id.clone(),
                            member_count: g.members.len() as i64,
                            chat_type: 1,
                            ..Default::default()
                        });
                        for m in &g.members {
                            let resolved = s.storage.resolve_display_name(&m.mid, "");
                            let _ = s.storage.upsert_participant(&ParticipantRecord {
                                chat_id: chat_id.clone(),
                                member_id: m.mid.clone(),
                                phone_number: String::new(),
                                name: resolved,
                                role: m.role as u32,
                                avatar_download_id: String::new(),
                                avatar_local_path: String::new(),
                            });
                        }
                    }
                    let _ = s.storage.commit_transaction();
                    s.push_event(CoreEvent::ChatsUpdated);
                }
                for gid in group_ids_to_fetch {
                    let seq = sn.alloc_seq();
                    let _ = sn
                        .send_packet(
                            OP_GET_GROUP_INFO,
                            seq,
                            0,
                            &encode_get_group_info(active_udid, gid, seq),
                        )
                        .await;
                }
            }
            None
        }

        // RecoverPublicAccountsReply (452) — official accounts, channels, bots & business chats
        OP_RECOVER_PUBLIC_ACCOUNTS_REPLY => {
            if let Ok(rep) = RecoverPublicAccountsReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 452: status={} last={} pa={} users={}",
                        rep.status,
                        rep.last,
                        rep.public_accounts.len(),
                        rep.users.len()
                    ),
                );
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.begin_transaction();
                    for (mid, u) in &rep.users {
                        let cid = if !u.phone_number.is_empty() {
                            u.phone_number.clone()
                        } else {
                            mid.clone()
                        };
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: cid,
                            phone_number: u.phone_number.clone(),
                            member_id: mid.clone(),
                            name: u.client_name.clone(),
                            avatar_download_id: u.download_id.clone(),
                            ..Default::default()
                        });
                    }
                    for pa in &rep.public_accounts {
                        let is_notes = pa.group_type == 5;
                        let is_business = !is_notes
                            && (!pa.crm_name.is_empty()
                                || pa.webhook_exists
                                || pa.group_type == 1
                                || pa.group_type == 6
                                || !pa.public_account_id.is_empty());
                        let chat_type = if is_notes {
                            4
                        } else if is_business {
                            3
                        } else {
                            2
                        };
                        let name = if is_notes {
                            "My Notes".to_string()
                        } else if !pa.group_name.trim().is_empty() {
                            pa.group_name.trim().to_string()
                        } else if !pa.group_uri.trim().is_empty() {
                            pa.group_uri.trim().to_string()
                        } else {
                            format!("Community #{}", pa.public_chat_id)
                        };
                        if !pa.public_account_id.is_empty() && !name.is_empty() {
                            let _ = s.storage.upsert_contact(&ContactRecord {
                                id: pa.public_account_id.clone(),
                                phone_number: pa.public_account_id.clone(),
                                member_id: pa.public_account_id.clone(),
                                name: name.clone(),
                                avatar_download_id: pa.icon_download_id.clone(),
                                ..Default::default()
                            });
                        }
                        if pa.public_chat_id > 0 {
                            let chat_id = format!("group:{}", pa.public_chat_id);
                            let _ = s.storage.upsert_chat(&ChatRecord {
                                id: chat_id.clone(),
                                is_group: !is_notes,
                                group_id: pa.public_chat_id,
                                peer_number: pa.public_account_id.clone(),
                                name: name.clone(),
                                avatar_download_id: pa.icon_download_id.clone(),
                                last_message_text: pa.tag_line.clone(),
                                is_pinned: false,
                                member_count: pa.subscribers_count.max(pa.watchers_count) as i64,
                                chat_type,
                                ..Default::default()
                            });
                            for m in &pa.members {
                                let resolved = s.storage.resolve_display_name(&m.mid, "");
                                let _ = s.storage.upsert_participant(&ParticipantRecord {
                                    chat_id: chat_id.clone(),
                                    member_id: m.mid.clone(),
                                    phone_number: String::new(),
                                    name: resolved,
                                    role: m.role as u32,
                                    avatar_download_id: String::new(),
                                    avatar_local_path: String::new(),
                                });
                            }
                        }
                    }
                    let _ = s.storage.commit_transaction();
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            } else {
                trace_log(shared, "DECODE 452: err");
            }
            None
        }

        // GetGroupInfoReply (105)
        OP_GET_GROUP_INFO_REPLY => {
            if let Ok(info) = GroupInfoReplyMsg::decode(body) {
                let chat_id = format!("group:{}", info.group_id);
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.begin_transaction();
                    let resolved_name = if !info.group_name.trim().is_empty() {
                        info.group_name
                    } else {
                        let names: Vec<String> = info
                            .members
                            .iter()
                            .filter_map(|m| {
                                let n = if !m.client_name.trim().is_empty() {
                                    m.client_name.trim().to_string()
                                } else {
                                    s.storage.resolve_display_name(&m.phone_number, "")
                                };
                                if n.is_empty() || n == "Unknown" {
                                    None
                                } else {
                                    Some(n)
                                }
                            })
                            .take(3)
                            .collect();
                        if names.is_empty() {
                            format!("Group #{}", info.group_id)
                        } else {
                            names.join(", ")
                        }
                    };
                    let _ = s.storage.upsert_chat(&ChatRecord {
                        id: chat_id.clone(),
                        is_group: true,
                        group_id: info.group_id,
                        name: resolved_name,
                        avatar_download_id: info.icon_download_id,
                        member_count: info.members.len() as i64,
                        chat_type: 1,
                        ..Default::default()
                    });
                    for m in &info.members {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: m.phone_number.clone(),
                            phone_number: m.phone_number.clone(),
                            name: m.client_name.clone(),
                            avatar_download_id: m.download_id.clone(),
                            ..Default::default()
                        });
                        let _ = s.storage.upsert_participant(&ParticipantRecord {
                            chat_id: chat_id.clone(),
                            member_id: m.phone_number.clone(),
                            phone_number: m.phone_number.clone(),
                            name: m.client_name.clone(),
                            role: m.role,
                            avatar_download_id: m.download_id.clone(),
                            avatar_local_path: String::new(),
                        });
                    }
                    let _ = s.storage.commit_transaction();
                    s.push_event(CoreEvent::ParticipantsUpdated { chat_id });
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            }
            None
        }

        // GroupChanged (114) -> extract E2EE group chain key from CGroupSecurityAttributes & ACK (115)
        OP_GROUP_CHANGED => {
            if let Ok(gc) = GroupChangedMsg::decode(body) {
                let mut key_status = "none".to_string();
                let mut should_ack = true;
                let mut replay_312: Vec<End2EndRecvSecureGroupMsg> = Vec::new();
                if !gc.encrypted_secret.is_empty() && gc.from_cid > 0 {
                    if let Ok(mut s) = shared.lock() {
                        match s.e2ee.decrypt_group_key_114(
                            gc.group_id,
                            gc.from_cid,
                            gc.group_ratchet_count,
                            &gc.ratchet,
                            &gc.encrypted_secret,
                            &gc.message_tag,
                        ) {
                            Ok(()) => {
                                let path = s.e2ee_path.clone();
                                s.e2ee.save(&path);
                                key_status = "ok".to_string();
                                let mut remaining = Vec::new();
                                for p in s.pending_312.drain(..) {
                                    if p.group_id == gc.group_id {
                                        replay_312.push(p);
                                    } else {
                                        remaining.push(p);
                                    }
                                }
                                s.pending_312 = remaining;
                            }
                            Err(crate::e2ee::E2eeError::NoSession(cid)) => {
                                key_status = format!("no_session({cid})");
                                should_ack = false;
                            }
                            Err(e) => {
                                key_status = format!("err({e})");
                            }
                        }
                    }
                }
                trace_log(
                    shared,
                    &format!(
                        "DECODE 114: gid={} tok={} flags=0x{:x} from_cid={} cnt={} sec_len={} key={} members={}",
                        gc.group_id,
                        gc.message_token,
                        gc.flags,
                        gc.from_cid,
                        gc.group_ratchet_count,
                        gc.encrypted_secret.len(),
                        key_status,
                        gc.members.len()
                    ),
                );
                if should_ack {
                    let ack_seq = sn.alloc_seq();
                    let _ = sn
                        .send_packet(
                            OP_GROUP_CHANGED_ACK,
                            ack_seq,
                            0,
                            &encode_group_changed_ack(gc.group_id, gc.message_token, 0),
                        )
                        .await;
                }
                // Replay any pending OP 312 messages for this group in ascending counter order!
                replay_312.sort_by_key(|p| p.group_ratchet_counter);
                for pmsg in replay_312 {
                    let dec = shared.lock().ok().and_then(|mut s| {
                        let res = s.e2ee.decrypt_group_312_with_thumb(
                            pmsg.group_id,
                            pmsg.sender_cid,
                            pmsg.nonce_lo,
                            pmsg.group_ratchet_counter,
                            &pmsg.encrypted_data,
                            &pmsg.data_tag,
                            &pmsg.encrypted_thumb,
                            &pmsg.thumb_tag,
                        );
                        if res.is_ok() {
                            s.failed_312_counts.remove(&pmsg.message_token);
                            let path = s.e2ee_path.clone();
                            s.e2ee.save(&path);
                        }
                        res.ok()
                    });
                    if let Some((pt, thumb)) = dec {
                        save_decrypted_group_312(shared, sn, &pmsg, &pt, &thumb).await;
                    }
                }
            }
            None
        }

        // End2EndInitiateSecondarySyncReply (351)
        OP_END2END_INITIATE_SECONDARY_SYNC_REPLY => {
            let mut r = crate::codec::Reader::new(body);
            let seq = r.read_u32_or_default();
            let status = r.read_u32_or_default();
            trace_log(shared, &format!("DECODE 351: seq={seq} status={status}"));
            None
        }

        // SecureSecretSyncInd (291) -> decrypt account E2EE identity key using pending QR key & ACK 292
        OP_SECURE_SECRET_SYNC_IND => {
            if body.len() >= 28 {
                let mut r = crate::codec::Reader::new(body);
                let udid = r.read_fixed::<20>().unwrap_or([0u8; 20]);
                let token = r.read_u64_or_default();
                let blob = &body[28..];
                let mut decrypted_ok = false;
                let mut reconnect_creds: Option<([u8; 20], [u8; 32])> = None;
                if let Ok(mut s) = shared.lock() {
                    if let Some(dir) = s.media_dir.parent() {
                        let _ = std::fs::write(dir.join("secret_sync_291.bin"), blob);
                    }
                    if let Some(qr_priv) = s.e2ee.pending_qr_priv() {
                        if let Ok(acc_priv) = decrypt_secret_sync_291(&qr_priv, blob) {
                            s.e2ee.account_id_priv_hex = Some(hex::encode(acc_priv));
                            s.e2ee.pending_qr_priv_hex = None;
                            let path = s.e2ee_path.clone();
                            s.e2ee.save(&path);
                            decrypted_ok = true;
                            if let Ok(Some(acc)) = s.storage.load_account() {
                                if let (Ok(u), Ok(k)) = (
                                    decode_udid_hex(&acc.udid_hex),
                                    decode_device_key_hex(&acc.device_key_hex),
                                ) {
                                    reconnect_creds = Some((u, k));
                                }
                            }
                        }
                    }
                }
                let mut ack = Vec::with_capacity(9);
                ack.extend_from_slice(&token.to_le_bytes());
                ack.push(1u8);
                let seq = sn.alloc_seq();
                let res = sn.send_packet(OP_SECURE_SECRET_SYNC_ACK, seq, 0, &ack).await;
                trace_log(
                    shared,
                    &format!(
                        "DECODE 291: token={token} blob_len={} udid_match={} decrypted={} reconnect={} -> TX 292 ok={}",
                        blob.len(),
                        udid == *active_udid,
                        decrypted_ok,
                        reconnect_creds.is_some(),
                        res.is_ok()
                    ),
                );
                if decrypted_ok {
                    // Let SN process TX 292 before reconnecting with the newly unlocked E2EE identity key.
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    return reconnect_creds
                        .map(|(u, k)| IncomingAction::ReconnectActivated(u, k));
                }
            }
            None
        }

        // End2EndRecvStartSession (305) -> initialize Double Ratchet session (own device OR peer) & ACK 324 (`0x144`)
        OP_END2END_RECV_START_SESSION => {
            if let Ok(msg) = End2EndRecvStartSessionMsg::decode(body) {
                let (status, is_own_device, detail) = if let Ok(mut s) = shared.lock() {
                    match s.e2ee.handle_start_session_305(
                        msg.sender_cid,
                        msg.token,
                        &msg.sender_identity_pub,
                        &msg.our_prekey_pub1,
                        &msg.sender_eph1,
                        &msg.sender_eph2,
                    ) {
                        Ok(is_own) => {
                            let path = s.e2ee_path.clone();
                            s.e2ee.save(&path);
                            (0u32, is_own, if is_own { "own_ok" } else { "peer_ok" }.to_string())
                        }
                        Err(e) => (
                            1u32,
                            false,
                            format!("err={e} pk_cnt={}", s.e2ee.prekeys.len()),
                        ),
                    }
                } else {
                    (1u32, false, "lock_err".to_string())
                };
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_END2END_RECV_START_SESSION_ACK,
                        ack_seq,
                        0,
                        &encode_end2end_start_session_ack(msg.token, status),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 305: cid={} own={} status={} ({detail}) -> TX 324 ok={}",
                        msg.sender_cid, is_own_device, status, ack_ok
                    ),
                );
                if status == 0 {
                    // Replay any buffered OP 306 messages from this sender_cid now that session is ready!
                    let replay_306: Vec<End2EndRecvSecureMsg> = shared
                        .lock()
                        .ok()
                        .map(|mut s| {
                            let mut matched = Vec::new();
                            let mut rest = Vec::new();
                            for p in s.pending_306.drain(..) {
                                if p.sender_cid == msg.sender_cid {
                                    matched.push(p);
                                } else {
                                    rest.push(p);
                                }
                            }
                            s.pending_306 = rest;
                            matched
                        })
                        .unwrap_or_default();
                    for pmsg in replay_306 {
                        let is_own_echo = (pmsg.flags & 0x10) != 0;
                        let dec = shared.lock().ok().and_then(|mut s| {
                            let res = s.e2ee.decrypt_peer_306(
                                pmsg.sender_cid,
                                is_own_echo,
                                &pmsg.ratchet,
                                &pmsg.encrypted_data,
                                &pmsg.data_tag,
                                &pmsg.encrypted_thumb,
                                &pmsg.thumb_tag,
                            );
                            if res.is_ok() {
                                s.failed_306_counts.remove(&pmsg.message_token);
                                let path = s.e2ee_path.clone();
                                s.e2ee.save(&path);
                            }
                            res.ok()
                        });
                        if let Some((pt, thumb)) = dec {
                            save_decrypted_peer_306(shared, sn, &pmsg, &pt, &thumb).await;
                        }
                    }

                    // Replenish prekeys if running low so peers can always initiate new E2EE sessions.
                    let topup_prekeys: Vec<[u8; 64]> = shared
                        .lock()
                        .ok()
                        .map(|mut s| {
                            if s.e2ee.account_id_priv().is_some() && s.e2ee.prekeys.len() < 15 {
                                let pks = s.e2ee.generate_prekeys(30);
                                let path = s.e2ee_path.clone();
                                s.e2ee.save(&path);
                                pks
                            } else {
                                Vec::new()
                            }
                        })
                        .unwrap_or_default();
                    if !topup_prekeys.is_empty() {
                        let pk_seq = sn.alloc_seq();
                        let pk_ok = sn
                            .send_packet(
                                OP_SHARE_PREKEYS,
                                pk_seq,
                                0,
                                &encode_share_prekeys(0, &topup_prekeys),
                            )
                            .await
                            .is_ok();
                        trace_log(
                            shared,
                            &format!("TX_301_TOPUP: count={} ok={pk_ok}", topup_prekeys.len()),
                        );
                    }
                }
                if status == 0 && is_own_device {
                    let should_auto_sync = shared
                        .lock()
                        .map(|s| !s.sync_history_in_flight && s.storage.total_message_count() == 0)
                        .unwrap_or(false);
                    if should_auto_sync {
                        let (hs_ok, hs_enc) = start_sync_history_clean(shared, sn, active_udid).await;
                        trace_log(
                            shared,
                            &format!("TX_POST305_483: ok={hs_ok} enc={hs_enc}"),
                        );
                    }
                }
            } else {
                trace_log(shared, "DECODE 305: parse_err");
            }
            None
        }

        // End2EndRecvSecureMsg (306 / 0x132) -> 1:1 E2EE incoming message (peer or own-device echo)
        OP_END2END_RECV_SECURE_MSG => {
            match End2EndRecvSecureMsg::decode(body) {
                Ok(msg) => {
                    let is_own_echo = (msg.flags & 0x10) != 0;
                    let dec_res = shared.lock().ok().map(|mut s| {
                        let res = s.e2ee.decrypt_peer_306(
                            msg.sender_cid,
                            is_own_echo,
                            &msg.ratchet,
                            &msg.encrypted_data,
                            &msg.data_tag,
                            &msg.encrypted_thumb,
                            &msg.thumb_tag,
                        );
                        if res.is_ok() {
                            s.failed_306_counts.remove(&msg.message_token);
                            let path = s.e2ee_path.clone();
                            s.e2ee.save(&path);
                        }
                        res
                    });

                    match dec_res {
                        Some(Ok((pt, thumb))) => {
                            save_decrypted_peer_306(shared, sn, &msg, &pt, &thumb).await;
                        }
                        Some(Err(e)) => {
                            let fail_count = if let Ok(mut s) = shared.lock() {
                                if !s
                                    .pending_306
                                    .iter()
                                    .any(|p| p.message_token == msg.message_token)
                                {
                                    if s.pending_306.len() >= 64 {
                                        s.pending_306.remove(0);
                                    }
                                    s.pending_306.push(msg.clone());
                                }
                                let cnt = s.failed_306_counts.entry(msg.message_token).or_insert(0);
                                *cnt = cnt.saturating_add(1);
                                *cnt
                            } else {
                                1
                            };
                            trace_log(
                                shared,
                                &format!(
                                    "DECODE 306 ERR: cid={} tok={} flags=0x{:x} mt={} cnt={fail_count} err={e}",
                                    msg.sender_cid, msg.message_token, msg.flags, msg.media_type
                                ),
                            );
                            // Never auto-send OP 350 (End2EndInitiateSecondarySync): that triggers
                            // an unwanted "Open QR scanner" push notification on the user's phone.
                            // Instead, after repeated failure (no OP 305 arrived in the same batch),
                            // send Viber's E2EE decryption error ACK (`0x14111a688`) so the sender
                            // re-establishes a session (`OP 305`) and resends the message.
                            if fail_count >= 2 {
                                let err_code: u16 =
                                    6u16 | (((msg.flags as u16) & 0xFFF0) << 11);
                                let detail = if is_own_echo {
                                    "missing"
                                } else {
                                    "invalidSessionPeer"
                                };
                                let ack_seq = sn.alloc_seq();
                                let ack_ok = sn
                                    .send_packet(
                                        OP_MESSAGE_RECEIVED_ACK,
                                        ack_seq,
                                        0,
                                        &encode_message_received_ack_with_detail(
                                            msg.message_token,
                                            err_code,
                                            detail,
                                        ),
                                    )
                                    .await
                                    .is_ok();
                                trace_log(
                                    shared,
                                    &format!(
                                        "TX_76_ERR_306: tok={} err_code=0x{:x} ok={ack_ok}",
                                        msg.message_token, err_code
                                    ),
                                );
                            }
                        }
                        None => {}
                    }
                }
                Err(e) => {
                    trace_log(shared, &format!("DECODE 306 PARSE_ERR: len={} err={e}", body.len()));
                }
            }
            None
        }

        // End2EndRecvSecureGroupMsg (312 / 0x138) -> decrypt via group "ratc" chain key
        OP_END2END_RECV_SECURE_GROUP_MSG => {
            if let Ok(msg) = End2EndRecvSecureGroupMsg::decode(body) {
                let dec_res = shared.lock().ok().map(|mut s| {
                    let res = s.e2ee.decrypt_group_312_with_thumb(
                        msg.group_id,
                        msg.sender_cid,
                        msg.nonce_lo,
                        msg.group_ratchet_counter,
                        &msg.encrypted_data,
                        &msg.data_tag,
                        &msg.encrypted_thumb,
                        &msg.thumb_tag,
                    );
                    if res.is_ok() {
                        s.failed_312_counts.remove(&msg.message_token);
                        let path = s.e2ee_path.clone();
                        s.e2ee.save(&path);
                    }
                    res
                });

                match dec_res {
                    Some(Ok((pt, thumb))) => {
                        save_decrypted_group_312(shared, sn, &msg, &pt, &thumb).await;
                    }
                    Some(Err(e)) => {
                        let fail_count = if let Ok(mut s) = shared.lock() {
                            if !s.pending_312.iter().any(|p| p.message_token == msg.message_token) {
                                if s.pending_312.len() >= 128 {
                                    s.pending_312.remove(0);
                                }
                                s.pending_312.push(msg.clone());
                            }
                            let cnt = s.failed_312_counts.entry(msg.message_token).or_insert(0);
                            *cnt = cnt.saturating_add(1);
                            *cnt
                        } else {
                            1
                        };
                        trace_log(
                            shared,
                            &format!(
                                "DECODE 312 ERR: gid={} tok={} cnt={} cid={} fails={fail_count} err={e}",
                                msg.group_id,
                                msg.message_token,
                                msg.group_ratchet_counter,
                                msg.sender_cid,
                            ),
                        );
                        // Never auto-send OP 350 here (it pushes "Open QR scanner" to the phone).
                        // If a queued group message still fails on redelivery (e.g. its counter
                        // is older than our persisted ratchet), send error ACK so SN stops the
                        // 60-second redelivery loop and senders refresh group keys if needed.
                        if fail_count >= 2 {
                            let ack_seq = sn.alloc_seq();
                            let ack_ok = sn
                                .send_packet(
                                    OP_MESSAGE_RECEIVED_ACK,
                                    ack_seq,
                                    0,
                                    &encode_message_received_ack_with_detail(
                                        msg.message_token,
                                        6,
                                        "invalidGroupKey",
                                    ),
                                )
                                .await
                                .is_ok();
                            trace_log(
                                shared,
                                &format!(
                                    "TX_76_ERR_312: tok={} ok={ack_ok}",
                                    msg.message_token
                                ),
                            );
                        }
                    }
                    None => {}
                }
            }
            None
        }

        // GroupMessageLike (337 / 0x151) -> ACK 338 with LikeToken & update local message reactions
        OP_GROUP_MESSAGE_LIKE => {
            if let Ok(like) = GroupMessageLikeMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_GROUP_MESSAGE_LIKE_ACK,
                        ack_seq,
                        0,
                        &encode_group_message_like_ack(like.like_token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 337: gid={} like_tok={} msg_tok={} action={} -> TX 338 ok={ack_ok}",
                        like.group_id, like.like_token, like.message_token, like.action
                    ),
                );
                if like.message_token > 0 {
                    let emoji = if !like.emoji.is_empty() {
                        like.emoji.clone()
                    } else {
                        match like.reaction {
                            2 => "😂".to_string(),
                            3 => "😮".to_string(),
                            4 => "😢".to_string(),
                            5 => "😡".to_string(),
                            _ => "❤️".to_string(),
                        }
                    };
                    if let Ok(mut s) = shared.lock() {
                        let actor = s.storage.resolve_display_name(&like.sender_mid, "");
                        if let Ok(Some(cid)) = s.storage.set_message_reaction(
                            like.message_token,
                            &emoji,
                            &actor,
                            like.action != 0,
                        ) {
                            s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                        }
                    }
                }
            } else {
                trace_log(shared, "DECODE 337: err");
            }
            None
        }

        // ShareSecureMessagePrekeysRequest (319) -> upload persisted X25519 prekeys (301) if E2EE key exists
        OP_SHARE_PREKEYS_REQUEST => {
            let mut r = crate::codec::Reader::new(body);
            let token = r.read_u64_or_default();
            let req_count = (r.read_u32_or_default() as usize).clamp(1, 50);
            let prekeys: Vec<[u8; 64]> = if let Ok(mut s) = shared.lock() {
                if s.e2ee.account_id_priv().is_some() {
                    let pks = s.e2ee.generate_prekeys(req_count);
                    let path = s.e2ee_path.clone();
                    s.e2ee.save(&path);
                    pks
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            let seq = sn.alloc_seq();
            let ok = sn
                .send_packet(OP_SHARE_PREKEYS, seq, 0, &encode_share_prekeys(token, &prekeys))
                .await
                .is_ok();
            trace_log(
                shared,
                &format!(
                    "DECODE 319: req_count={req_count} -> TX 301 count={} ok={ok}",
                    prekeys.len()
                ),
            );
            None
        }

        // SyncDataToMyDevicesReply (484, struct 0x1458c412c: Status(u8), Seq(u32), Token(u64))
        OP_SYNC_DATA_TO_MY_DEVICES_REPLY_1 => {
            let mut r = crate::codec::Reader::new(body);
            let status = r.read_u8_or_default();
            let seq = r.read_u32_or_default();
            let token = r.read_u64_or_default();
            trace_log(
                shared,
                &format!("DECODE 484: status={status} seq={seq} token={token}"),
            );
            None
        }

        // SyncDataFromMyOtherDevice (485) -> ACK 486, decrypt if E2EE, handle SyncHistory flow
        OP_SYNC_DATA_TO_MY_DEVICES_REPLY_2 => {
            let Ok(msg) = SyncDataFromMyOtherDeviceMsg::decode(body) else {
                trace_log(shared, "DECODE 485: err");
                return None;
            };
            let ack_seq = sn.alloc_seq();
            let _ = sn
                .send_packet(
                    OP_SYNC_DATA_TO_MY_DEVICES_REPLY_3,
                    ack_seq,
                    0,
                    &encode_sync_data_from_other_device_ack(active_udid, msg.token),
                )
                .await;

            let plain_bytes: Option<Vec<u8>> =
                if (msg.sync_flags & 4) != 0 || msg.encrypted_data.starts_with(b"{") {
                    Some(msg.encrypted_data.clone())
                } else {
                    shared.lock().ok().and_then(|mut s| {
                        let res = s
                            .e2ee
                            .decrypt_sync_data(
                                msg.from_cid,
                                &msg.ratchet,
                                &msg.encrypted_data,
                                &msg.data_tag,
                            )
                            .ok();
                        if res.is_some() {
                            let path = s.e2ee_path.clone();
                            s.e2ee.save(&path);
                        }
                        res
                    })
                };

            let json_val = plain_bytes
                .as_deref()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok());
            let msg_type = json_val
                .as_ref()
                .and_then(|v| v.get("Type").and_then(|x| x.as_str()))
                .unwrap_or("");
            let action = json_val
                .as_ref()
                .and_then(|v| v.get("Action").and_then(|x| x.as_str()))
                .unwrap_or("");
            let json_keys: String = json_val
                .as_ref()
                .and_then(|v| v.as_object())
                .map(|m| m.keys().cloned().collect::<Vec<_>>().join(","))
                .unwrap_or_default();
            let udid_hex_local = hex::encode(active_udid);
            let sec_eq = json_val
                .as_ref()
                .and_then(|v| v.get("SecondaryID").and_then(|x| x.as_str()))
                .map(|sid| sid.eq_ignore_ascii_case(&udid_hex_local))
                .unwrap_or(false);
            trace_log(
                shared,
                &format!(
                    "DECODE 485: enc_len={} from_cid={} op={} flags={} decrypted={} sec_eq={} type={msg_type} action={action} has_dl={} keys=[{json_keys}]",
                    msg.encrypted_data.len(),
                    msg.from_cid,
                    msg.op_code,
                    msg.sync_flags,
                    plain_bytes.is_some(),
                    sec_eq,
                    !msg.download_id.is_empty()
                ),
            );

            if msg_type == "SyncHistory" {
                match action {
                    "Handshake" => {
                        // Phone echoed back Handshake -> send Action: "Request" (0x1404fc4d0)
                        // Omit FromToken (FromToken is an upper-bound pagination watermark for OLDER
                        // messages; omitting it exports the latest messages from NOW backwards!).
                        let should_send = if let Ok(mut s) = shared.lock() {
                            let now = now_unix_secs();
                            if now.saturating_sub(s.last_sync_request_ts) >= 3 {
                                s.last_sync_request_ts = now;
                                s.sync_history_in_flight = true;
                                s.push_event(CoreEvent::SyncProgress {
                                    stage: "Approve chat history sync on your phone (open Viber on phone)...".into(),
                                    percent: 35,
                                });
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if should_send {
                            let req_json = sync_history_request_json(active_udid, None);
                            let (req_ok, req_enc) =
                                send_sync_history_json(shared, sn, active_udid, &req_json).await;
                            trace_log(
                                shared,
                                &format!("TX_SYNC_REQUEST_483: ok={req_ok} enc={req_enc} has_from_tok=false"),
                            );
                        }
                    }
                    "Reply" => {
                        let st = json_val
                            .as_ref()
                            .and_then(|v| v.get("Status").and_then(|x| x.as_str()))
                            .unwrap_or("");
                        trace_log(shared, &format!("SYNC_HISTORY_REPLY: status={st}"));
                        if let Ok(mut s) = shared.lock() {
                            if st.eq_ignore_ascii_case("Accepted") || st == "1" {
                                s.sync_history_in_flight = true;
                                s.push_event(CoreEvent::SyncProgress {
                                    stage: "Phone accepted sync, preparing history...".into(),
                                    percent: 15,
                                });
                            } else {
                                s.sync_history_in_flight = false;
                                s.push_event(CoreEvent::SyncProgress {
                                    stage: format!("Phone sync {st} — click Sync to retry"),
                                    percent: 100,
                                });
                            }
                        }
                    }
                    "Accepted" => {
                        if let Ok(mut s) = shared.lock() {
                            s.sync_history_in_flight = true;
                            s.push_event(CoreEvent::SyncProgress {
                                stage: "Phone accepted sync, preparing history...".into(),
                                percent: 15,
                            });
                        }
                    }
                    "Progress" | "Progress changed" => {
                        let p = json_val
                            .as_ref()
                            .and_then(|v| v.get("Progress").and_then(|x| x.as_u64()))
                            .unwrap_or(50)
                            .clamp(0, 100);
                        let ui_p = (15 + (p * 45) / 100).clamp(15, 60) as u8;
                        if let Ok(mut s) = shared.lock() {
                            s.sync_history_in_flight = true;
                            s.push_event(CoreEvent::SyncProgress {
                                stage: format!("Syncing from phone ({p}%)..."),
                                percent: ui_p,
                            });
                        }
                    }
                    "Paused" => {
                        if let Ok(mut s) = shared.lock() {
                            s.push_event(CoreEvent::SyncProgress {
                                stage: "History sync paused on phone".into(),
                                percent: 50,
                            });
                        }
                    }
                    "Resumed" => {
                        if let Ok(mut s) = shared.lock() {
                            s.push_event(CoreEvent::SyncProgress {
                                stage: "Resuming chat history sync...".into(),
                                percent: 60,
                            });
                        }
                    }
                    "Canceled" | "Error" => {
                        if let Ok(mut s) = shared.lock() {
                            s.sync_history_in_flight = false;
                            s.push_event(CoreEvent::SyncProgress {
                                stage: format!("History sync {action}"),
                                percent: 100,
                            });
                        }
                    }
                    "Completed" => {
                        let dl_id = json_val
                            .as_ref()
                            .and_then(|v| v.get("DownloadID").and_then(|x| x.as_str()))
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| msg.download_id.clone());
                        let dl_ep = json_val
                            .as_ref()
                            .and_then(|v| v.get("DownloadEP").and_then(|x| x.as_str()))
                            .unwrap_or("")
                            .to_string();
                        let (dl_url_tpl, my_phone_dl) = shared
                            .lock()
                            .ok()
                            .map(|s| (s.download_url.clone(), s.status.phone_number.clone()))
                            .unwrap_or_default();
                        trace_log(
                            shared,
                            &format!(
                                "SYNC_HISTORY_COMPLETED: has_dl_id={} has_dl_ep={} has_tpl={}",
                                !dl_id.is_empty(),
                                !dl_ep.is_empty(),
                                !dl_url_tpl.is_empty()
                            ),
                        );
                        if !dl_id.is_empty() {
                            let (db_path, media_dir, my_phone, my_mid) = shared
                                .lock()
                                .ok()
                                .map(|mut s| {
                                    s.push_event(CoreEvent::SyncProgress {
                                        stage: "Downloading chat history archive...".into(),
                                        percent: 62,
                                    });
                                    (
                                        s.db_path.clone(),
                                        s.media_dir.clone(),
                                        s.status.phone_number.clone(),
                                        s.status.member_id.clone(),
                                    )
                                })
                                .unwrap_or_default();
                            let dl_seq = sn.alloc_seq();
                            let shared_bg = Arc::clone(shared);
                            let web_bg = web.clone();
                            tokio::spawn(async move {
                                let tpl_opt = if dl_url_tpl.is_empty() {
                                    None
                                } else {
                                    Some(dl_url_tpl.as_str())
                                };
                                match web_bg
                                    .download_history_archive(
                                        &dl_id,
                                        &udid_hex_local,
                                        &my_phone_dl,
                                        current_system_type(),
                                        dl_seq,
                                        tpl_opt,
                                        None,
                                    )
                                    .await
                                {
                                    Ok(raw_bytes) => {
                                        trace_log(
                                            &shared_bg,
                                            &format!(
                                                "HISTORY_DL_OK: bytes={} is_zip={}",
                                                raw_bytes.len(),
                                                raw_bytes.starts_with(b"PK\x03\x04")
                                            ),
                                        );
                                        if let Ok(mut s) = shared_bg.lock() {
                                            s.push_event(CoreEvent::SyncProgress {
                                                stage: "Decrypting chat history...".into(),
                                                percent: 72,
                                            });
                                        }
                                        let zip_bytes = if raw_bytes.starts_with(b"PK\x03\x04") {
                                            Ok(raw_bytes)
                                        } else if !dl_ep.is_empty() {
                                            parse_download_ep(&dl_ep).and_then(
                                                |(_fl, key, tag)| {
                                                    decrypt_viber_file(&key, &raw_bytes, &tag)
                                                },
                                            )
                                        } else {
                                            Ok(raw_bytes)
                                        };
                                        match zip_bytes {
                                            Ok(zb) => {
                                                let shared_imp = Arc::clone(&shared_bg);
                                                let imp_res = tokio::task::spawn_blocking(move || {
                                                    let bg_storage = Storage::open(&db_path)
                                                        .map_err(|e| format!("open db: {e}"))?;
                                                    import_history_zip_with_progress(
                                                        &bg_storage,
                                                        &zb,
                                                        &my_phone,
                                                        &my_mid,
                                                        Some(&media_dir),
                                                        |pct| {
                                                            let ui_p =
                                                                (74 + ((pct as u32) * 25) / 100)
                                                                    .clamp(74, 99)
                                                                    as u8;
                                                            if let Ok(mut s) = shared_imp.lock() {
                                                                s.push_event(
                                                                    CoreEvent::SyncProgress {
                                                                        stage: format!(
                                                                            "Importing chat history ({pct}%)..."
                                                                        ),
                                                                        percent: ui_p,
                                                                    },
                                                                );
                                                            }
                                                        },
                                                    )
                                                    .map_err(|e| format!("{e}"))
                                                })
                                                .await;
                                                match imp_res {
                                                    Ok(Ok(stats)) => {
                                                        if let Ok(mut s) = shared_bg.lock() {
                                                            s.sync_history_in_flight = false;
                                                            s.status.needs_metadata_resync = false;
                                                            s.push_event(CoreEvent::ChatsUpdated);
                                                            s.push_event(CoreEvent::SyncProgress {
                                                                stage: format!(
                                                                    "Imported {} messages",
                                                                    stats.direct_messages
                                                                        + stats.group_messages
                                                                ),
                                                                percent: 100,
                                                            });
                                                        }
                                                        trace_log(
                                                            &shared_bg,
                                                            &format!(
                                                                "HISTORY_IMPORT: files={} direct={} group={} chats={} thumbs={}",
                                                                stats.files_processed,
                                                                stats.direct_messages,
                                                                stats.group_messages,
                                                                stats.chats_touched,
                                                                stats.thumbnails_saved
                                                            ),
                                                        );
                                                    }
                                                    Ok(Err(e)) => {
                                                        trace_log(
                                                            &shared_bg,
                                                            &format!("HISTORY_IMPORT_ERR: {e}"),
                                                        );
                                                        if let Ok(mut s) = shared_bg.lock() {
                                                            s.sync_history_in_flight = false;
                                                            s.push_event(CoreEvent::SyncProgress {
                                                                stage: "History import failed"
                                                                    .into(),
                                                                percent: 100,
                                                            });
                                                        }
                                                    }
                                                    Err(e) => {
                                                        trace_log(
                                                            &shared_bg,
                                                            &format!("HISTORY_JOIN_ERR: {e}"),
                                                        );
                                                        if let Ok(mut s) = shared_bg.lock() {
                                                            s.sync_history_in_flight = false;
                                                            s.push_event(CoreEvent::SyncProgress {
                                                                stage: "History import failed"
                                                                    .into(),
                                                                percent: 100,
                                                            });
                                                        }
                                                    }
                                                }
                                            }
                                            Err(e) => {
                                                trace_log(
                                                    &shared_bg,
                                                    &format!("HISTORY_DECRYPT_ERR: {e}"),
                                                );
                                                if let Ok(mut s) = shared_bg.lock() {
                                                    s.sync_history_in_flight = false;
                                                    s.push_event(CoreEvent::SyncProgress {
                                                        stage: "History decrypt failed".into(),
                                                        percent: 100,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        trace_log(&shared_bg, &format!("HISTORY_DL_ERR: {e}"));
                                        if let Ok(mut s) = shared_bg.lock() {
                                            s.sync_history_in_flight = false;
                                            s.push_event(CoreEvent::SyncProgress {
                                                stage: "History download failed".into(),
                                                percent: 100,
                                            });
                                        }
                                    }
                                }
                            });
                        } else if let Ok(mut s) = shared.lock() {
                            s.sync_history_in_flight = false;
                            s.push_event(CoreEvent::SyncProgress {
                                stage: "History sync completed (empty)".into(),
                                percent: 100,
                            });
                        }
                    }
                    _ => {}
                }
            }
            None
        }

        // GetRecentMessagesReply (134) — signals end of offline queue
        OP_GET_RECENT_MESSAGES_REPLY => {
            let status = body.get(20).copied().unwrap_or(0);
            trace_log(shared, &format!("DECODE 134: status={status} sn_cid={}", sn.cid));
            let self_details_query: Option<(Vec<String>, u8)> = if let Ok(mut s) = shared.lock() {
                s.initial_backlog_done = true;
                s.refresh_self_profile_from_storage();
                let need_self = s.status.avatar_download_id.is_empty()
                    || crate::storage::is_low_quality_name(&s.status.display_name);
                if need_self {
                    if !s.status.member_id.is_empty() {
                        Some((vec![s.status.member_id.clone()], 1))
                    } else if !s.status.phone_number.is_empty() {
                        Some((vec![s.status.phone_number.clone()], 0))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((ids, input_type)) = self_details_query {
                let seq_u = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_GET_USERS_DETAILS_V2,
                        seq_u,
                        0,
                        &encode_get_users_details_v2(active_udid, &ids, input_type, seq_u),
                    )
                    .await;
            }
            let seq_g2 = sn.alloc_seq();
            let r_g2 = sn
                .send_packet(
                    OP_RECOVER_GROUP_CHATS,
                    seq_g2,
                    0,
                    &encode_recover_group_chats(active_udid),
                )
                .await;
            let seq_g1 = sn.alloc_seq();
            let r_g1 = sn
                .send_packet(
                    OP_RECOVER_GROUPS,
                    seq_g1,
                    0,
                    &encode_recover_groups(active_udid),
                )
                .await;
            let seq_pa = sn.alloc_seq();
            let r_pa = sn
                .send_packet(
                    OP_RECOVER_PUBLIC_ACCOUNTS,
                    seq_pa,
                    0,
                    &encode_recover_public_accounts(active_udid),
                )
                .await;
            let should_auto_sync = shared
                .lock()
                .map(|s| {
                    !s.sync_history_in_flight
                        && !s.e2ee.own_device_sessions.is_empty()
                        && s.storage.total_message_count() == 0
                })
                .unwrap_or(false);
            let (r_hs, enc_hs) = if should_auto_sync {
                start_sync_history_clean(shared, sn, active_udid).await
            } else {
                (false, false)
            };
            trace_log(
                shared,
                &format!(
                    "TX_POST134: 449={} 184={} 451={} 483={} enc={}",
                    r_g2.is_ok(),
                    r_g1.is_ok(),
                    r_pa.is_ok(),
                    r_hs,
                    enc_hs
                ),
            );
            trigger_business_app_enrichment(shared, sn, active_udid).await;
            None
        }

        // UpdatePublicGroups (217) — communities & channels pushed by SN
        OP_UPDATE_PUBLIC_GROUPS => {
            if let Ok(upd) = UpdatePublicGroupsMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 217: groups={} token={}",
                        upd.groups.len(),
                        upd.most_recent_token
                    ),
                );
                let mut gids = Vec::new();
                if let Ok(mut s) = shared.lock() {
                    if upd.most_recent_token > 0 {
                        s.advance_pg_token(upd.most_recent_token);
                    }
                    for g in &upd.groups {
                        let chat_id = format!("group:{}", g.group_id);
                        gids.push(g.group_id);
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: chat_id,
                            is_group: true,
                            group_id: g.group_id,
                            name: format!("Community #{}", g.group_id),
                            last_message_text: g.last_msg_text.clone(),
                            last_message_time: g.timestamp_ms,
                            chat_type: 2,
                            ..Default::default()
                        });
                    }
                    if !upd.groups.is_empty() {
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
                for gid in gids {
                    let seq = sn.alloc_seq();
                    let _ = sn
                        .send_packet(
                            OP_GET_PUBLIC_GROUP_INFO,
                            seq,
                            0,
                            &encode_get_public_group_info(active_udid, gid, seq),
                        )
                        .await;
                }
            } else {
                trace_log(shared, "DECODE 217: err");
            }
            None
        }

        // GetPersonalDetailsReply (729)
        OP_GET_PERSONAL_DETAILS_REPLY => {
            let mut r = crate::codec::Reader::new(body);
            let seq = r.read_u32_or_default();
            let status = r.read_u16_or_default();
            trace_log(shared, &format!("DECODE 729: seq={seq} status={status}"));
            None
        }

        // GroupSynched (138) — notifies desktop of active group chat + last token -> ACK 131
        OP_GROUP_SYNCHED => {
            if let Ok(gs) = GroupSynchedMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_GROUP_SYNCHED_ACK,
                        ack_seq,
                        0,
                        &encode_group_synched_ack(
                            active_udid,
                            gs.group_id,
                            gs.last_message_token,
                            gs.flags,
                        ),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 138: gid={} tok={} flags={} -> TX 131 ok={ack_ok}",
                        gs.group_id, gs.last_message_token, gs.flags
                    ),
                );
                if gs.group_id > 0 {
                    let chat_id = format!("group:{}", gs.group_id);
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: chat_id.clone(),
                            is_group: true,
                            group_id: gs.group_id,
                            name: format!("Group #{}", gs.group_id),
                            last_message_time: gs.time_sent as i64,
                            chat_type: 1,
                            ..Default::default()
                        });
                        if gs.last_message_token > 0 {
                            let _ = s
                                .storage
                                .mark_chat_messages_seen(&chat_id, gs.last_message_token);
                            let _ = s.storage.mark_chat_read(&chat_id);
                        }
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                    let seq = sn.alloc_seq();
                    let _ = sn
                        .send_packet(
                            OP_GET_GROUP_INFO,
                            seq,
                            0,
                            &encode_get_group_info(active_udid, gs.group_id, seq),
                        )
                        .await;
                }
            }
            None
        }

        // GetPublicGroupInfoReply (227)
        OP_GET_PUBLIC_GROUP_INFO_REPLY => {
            if let Ok(info) = PublicGroupInfoReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 227: gid={} status={} has_name={} watchers={}",
                        info.group_id,
                        info.status,
                        !info.group_name.is_empty(),
                        info.watchers_count
                    ),
                );
                if info.group_id > 0 && !info.group_name.is_empty() {
                    let chat_id = format!("group:{}", info.group_id);
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: chat_id,
                            is_group: true,
                            group_id: info.group_id,
                            name: info.group_name,
                            avatar_download_id: info.icon_download_id,
                            member_count: info.watchers_count as i64,
                            chat_type: 2,
                            ..Default::default()
                        });
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 227: err len={}", body.len()));
            }
            None
        }

        // AddressBookForSecondaryV2 (410)
        OP_ADDRESS_BOOK_FOR_SECONDARY_V2 => {
            if let Ok(ab) = AddressBookForSecondaryV2Msg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 410: contacts={} gen={} last={} clear={} seq={} udid_match={}",
                        ab.contacts.len(),
                        ab.gen_num,
                        ab.last_msg,
                        ab.clear_all,
                        ab.seq,
                        ab.udid == *active_udid
                    ),
                );
                let ack_seq = sn.alloc_seq();
                let ack_res = sn
                    .send_packet(
                        OP_ADDRESS_BOOK_FOR_SECONDARY_ACK,
                        ack_seq,
                        0,
                        &encode_address_book_for_secondary_ack(
                            active_udid,
                            ab.gen_num,
                            ab.last_msg,
                            ab.seq,
                        ),
                    )
                    .await;
                trace_log(shared, &format!("TX 171: ok={}", ack_res.is_ok()));
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.begin_transaction();
                    for c in &ab.contacts {
                        let _ = s.storage.upsert_phonebook_contact(&ContactRecord {
                            id: if !c.phone_number.is_empty() {
                                c.phone_number.clone()
                            } else {
                                c.mid.clone()
                            },
                            phone_number: c.phone_number.clone(),
                            member_id: c.mid.clone(),
                            name: c.client_name.clone(),
                            avatar_download_id: c.download_id.clone(),
                            ..Default::default()
                        });
                    }
                    let _ = s.storage.commit_transaction();
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            }
            None
        }

        // GetAppDetailsReply (399) — official brand names for `External:<app_id>` business chats
        OP_GET_APP_DETAILS_REPLY => {
            if let Ok(rep) = GetAppDetailsReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!(
                        "DECODE 399: status={} seq={} apps={}",
                        rep.status,
                        rep.seq,
                        rep.apps.len()
                    ),
                );
                if let Ok(mut s) = shared.lock() {
                    let mut updated = false;
                    let _ = s.storage.begin_transaction();
                    for app in &rep.apps {
                        if !app.name.trim().is_empty() {
                            if let Ok(true) =
                                s.storage.apply_business_app_metadata(app.app_id, &app.name, "")
                            {
                                updated = true;
                            }
                        }
                    }
                    let _ = s.storage.commit_transaction();
                    if updated {
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, "DECODE 399: err");
            }
            None
        }

        // GetUsersDetailsV2Reply (413) — non-authoritative profile/avatar enrichment (NEVER overwrites saved phonebook names or fabricates phantom chats)
        OP_GET_USERS_DETAILS_V2_REPLY => {
            if let Ok(rep) = GetUsersDetailsV2ReplyMsg::decode(body) {
                if let Ok(mut s) = shared.lock() {
                    let _ = s.storage.begin_transaction();
                    for u in &rep.users {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: if !u.phone_number.is_empty() {
                                u.phone_number.clone()
                            } else {
                                u.mid.clone()
                            },
                            phone_number: u.phone_number.clone(),
                            member_id: u.mid.clone(),
                            name: u.name.clone(),
                            avatar_download_id: u.download_id.clone(),
                            ..Default::default()
                        });
                        for key in [&u.mid, &u.phone_number] {
                            if !key.is_empty() && (!u.name.is_empty() || !u.download_id.is_empty()) {
                                let _ = s.storage.update_existing_peer_chat_metadata(
                                    key,
                                    &u.name,
                                    &u.download_id,
                                );
                            }
                        }
                    }
                    let _ = s.storage.commit_transaction();
                    if s.refresh_self_profile_from_storage() {
                        let st = s.status.state.clone();
                        let c_ok = s.status.connected;
                        let err = s.status.last_error.clone();
                        s.set_state(&st, c_ok, &err);
                    }
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            }
            None
        }

        // GetDownloadDetailsReply (529) — resolves numeric ObjectID -> real 0-02-... DownloadID
        OP_GET_DOWNLOAD_DETAILS_REPLY => {
            if let Ok(rep) = GetDownloadDetailsReplyMsg::decode(body) {
                trace_log(
                    shared,
                    &format!("DECODE 529: status={} items={}", rep.status, rep.items.len()),
                );
                let (media_dir, udid_hex_local, my_phone) = shared
                    .lock()
                    .ok()
                    .map(|s| {
                        (
                            s.media_dir.clone(),
                            hex::encode(*active_udid),
                            s.status.phone_number.clone(),
                        )
                    })
                    .unwrap_or_default();
                let _ = std::fs::create_dir_all(&media_dir);
                for it in rep.items {
                    let obj_str = it.object_id.to_string();
                    if rep.status != 0 || it.download_id.is_empty() {
                        if let Ok(mut s) = shared.lock() {
                            s.push_event(CoreEvent::MediaDownloadFailed {
                                download_id: obj_str,
                            });
                        }
                        continue;
                    }
                    let (media_type, enc_params_hex) = shared
                        .lock()
                        .ok()
                        .and_then(|s| {
                            let meta = s.storage.get_message_media_meta(&obj_str);
                            let _ = s.storage.update_resolved_download_id(
                                &obj_str,
                                &it.download_id,
                                &it.bucket_name,
                            );
                            meta
                        })
                        .unwrap_or((1, String::new()));
                    let is_photo = media_type == 1;
                    let bucket_opt = if it.bucket_name.is_empty() {
                        None
                    } else {
                        Some(it.bucket_name.as_str())
                    };
                    let dl_seq = sn.alloc_seq();
                    match web
                        .download_viber_media(
                            &it.download_id,
                            &udid_hex_local,
                            &my_phone,
                            current_system_type(),
                            dl_seq,
                            media_type,
                            bucket_opt,
                            is_photo,
                        )
                        .await
                    {
                        Ok(raw_bytes) => {
                            let final_bytes = if is_known_media_magic(&raw_bytes) {
                                raw_bytes
                            } else if let Some((key, tag)) = parse_enc_params_hex(&enc_params_hex) {
                                match decrypt_viber_file(&key, &raw_bytes, &tag) {
                                    Ok(pt) => pt,
                                    Err(_) if tag.iter().all(|&b| b == 0) => {
                                        let legacy_pt =
                                            decrypt_viber_file_legacy_zero_tag(&key, &raw_bytes);
                                        if is_known_media_magic(&legacy_pt) {
                                            trace_log(
                                                &shared,
                                                &format!(
                                                    "WARN_LEGACY_ZERO_TAG_MEDIA: dl={}",
                                                    it.download_id
                                                ),
                                            );
                                            legacy_pt
                                        } else {
                                            trace_log(
                                                &shared,
                                                &format!(
                                                    "ERR_MEDIA_MAC_FAILED: dl={} zero_tag_non_media",
                                                    it.download_id
                                                ),
                                            );
                                            continue;
                                        }
                                    }
                                    Err(e) => {
                                        trace_log(
                                            &shared,
                                            &format!(
                                                "ERR_MEDIA_MAC_FAILED: dl={} err={e}",
                                                it.download_id
                                            ),
                                        );
                                        continue;
                                    }
                                }
                            } else {
                                raw_bytes
                            };
                            let ext = detect_media_extension(&final_bytes, media_type, is_photo);
                            let safe_name: String = it
                                .download_id
                                .chars()
                                .map(|c| {
                                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                        c
                                    } else {
                                        '_'
                                    }
                                })
                                .collect();
                            let target_path = media_dir.join(format!("{safe_name}.{ext}"));
                            if std::fs::write(&target_path, &final_bytes).is_ok() {
                                let p_str = target_path.to_string_lossy().into_owned();
                                if let Ok(mut s) = shared.lock() {
                                    let _ = s
                                        .storage
                                        .update_media_local_path(&it.download_id, &p_str);
                                    s.push_event(CoreEvent::MediaDownloaded {
                                        download_id: obj_str,
                                        local_path: p_str.clone(),
                                    });
                                    s.push_event(CoreEvent::MediaDownloaded {
                                        download_id: it.download_id,
                                        local_path: p_str,
                                    });
                                }
                            }
                        }
                        Err(e) => {
                            trace_log(
                                shared,
                                &format!("MEDIA_DL_529_ERR: mt={media_type} err={e}"),
                            );
                            if let Ok(mut s) = shared.lock() {
                                s.push_event(CoreEvent::MediaDownloadFailed {
                                    download_id: obj_str,
                                });
                                s.push_event(CoreEvent::MediaDownloadFailed {
                                    download_id: it.download_id,
                                });
                            }
                        }
                    }
                }
            }
            None
        }

        // Typing (43 / 102)
        OP_SEND_USER_IS_TYPING => {
            let mut r = crate::codec::Reader::new(body);
            if r.read_fixed::<20>().is_ok() {
                let from = r.read_string_or_default();
                let active = r.read_i8_or_default() != 0;
                if !from.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        let sender = s.storage.resolve_display_name(&from, "");
                        s.push_event(CoreEvent::Typing {
                            chat_id: format!("peer:{from}"),
                            sender,
                            active,
                        });
                    }
                }
            }
            None
        }
        OP_SEND_GROUP_USER_IS_TYPING => {
            let mut r = crate::codec::Reader::new(body);
            if let Ok(gid) = r.read_u64() {
                let from = r.read_string_or_default();
                let active = r.read_i8_or_default() != 0;
                if let Ok(mut s) = shared.lock() {
                    let sender = s.storage.resolve_display_name(&from, "");
                    s.push_event(CoreEvent::Typing {
                        chat_id: format!("group:{gid}"),
                        sender,
                        active,
                    });
                }
            }
            None
        }

        // WebNotification (259) -> ACK 260 (UDID[20] + Token)
        OP_WEB_NOTIFICATION => {
            if let Ok(wn) = WebNotificationMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_WEB_NOTIFICATION_ACK,
                        ack_seq,
                        0,
                        &encode_web_notification_ack(active_udid, wn.token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 259: tok={} type={} -> TX 260 ok={ack_ok}",
                        wn.token, wn.notification_type
                    ),
                );
            } else {
                trace_log(shared, "DECODE 259: err");
            }
            None
        }

        // UpdateUnsavedContactDetails (265) -> safe non-authoritative contact/avatar update + ACK 266
        OP_UPDATE_UNSAVED_CONTACT_DETAILS => {
            if let Ok(uc) = UpdateUnsavedContactDetailsMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_UPDATE_UNSAVED_CONTACT_DETAILS_ACK,
                        ack_seq,
                        0,
                        &encode_update_unsaved_contact_details_ack(active_udid, uc.token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 265: tok={} flags={} has_av={} -> TX 266 ok={ack_ok}",
                        uc.token,
                        uc.flags,
                        !uc.download_id.is_empty()
                    ),
                );
                if !uc.phone_number.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: uc.phone_number.clone(),
                            phone_number: uc.phone_number.clone(),
                            name: uc.client_name.clone(),
                            avatar_download_id: uc.download_id.clone(),
                            ..Default::default()
                        });
                        let _ = s.storage.update_existing_peer_chat_metadata(
                            &uc.phone_number,
                            &uc.client_name,
                            &uc.download_id,
                        );
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, "DECODE 265: err");
            }
            None
        }

        // SyncPeerTrustTimestampRecv (382) -> ACK 347 (Token: u64)
        OP_SYNC_PEER_TRUST_TIMESTAMP_RECV => {
            if let Ok(pt) = SyncPeerTrustTimestampRecvMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_SYNC_PEER_TRUST_TIMESTAMP_ACK,
                        ack_seq,
                        0,
                        &encode_sync_peer_trust_timestamp_ack(pt.token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 382: entries={} tok={} -> TX 347 ok={ack_ok}",
                        pt.entries.len(),
                        pt.token
                    ),
                );
            } else {
                trace_log(shared, "DECODE 382: err");
            }
            None
        }

        // MessagesSynched (137) -> apply read/deleted markers & ACK 128
        OP_MESSAGES_SYNCHED => {
            if let Ok(ms) = MessagesSynchedMsg::decode(body) {
                let mut ack_read: Vec<u64> = Vec::new();
                let mut ack_del: Vec<u64> = Vec::new();
                if let Ok(mut s) = shared.lock() {
                    let mut changed_chats = HashSet::new();
                    for (peer, tok) in &ms.read_tokens {
                        ack_read.push(*tok);
                        let cid = s.storage.resolve_peer_chat_id(peer, "");
                        let _ = s.storage.mark_chat_messages_seen(&cid, *tok);
                        let _ = s.storage.mark_chat_read(&cid);
                        changed_chats.insert(cid);
                    }
                    for (gid, tok) in &ms.read_group_tokens {
                        ack_read.push(*tok);
                        let cid = format!("group:{gid}");
                        let _ = s.storage.mark_chat_messages_seen(&cid, *tok);
                        let _ = s.storage.mark_chat_read(&cid);
                        changed_chats.insert(cid);
                    }
                    let keep_deleted = s.storage.get_meta_bool("morphe_keep_deleted", true);
                    for (_, tok) in &ms.deleted_tokens {
                        ack_del.push(*tok);
                        let res = if keep_deleted {
                            s.storage.mark_message_deleted_remotely(*tok)
                        } else {
                            s.storage.delete_message(*tok)
                        };
                        if let Ok(Some(cid)) = res {
                            changed_chats.insert(cid);
                        }
                    }
                    for (_, tok) in &ms.deleted_group_tokens {
                        ack_del.push(*tok);
                        let res = if keep_deleted {
                            s.storage.mark_message_deleted_remotely(*tok)
                        } else {
                            s.storage.delete_message(*tok)
                        };
                        if let Ok(Some(cid)) = res {
                            changed_chats.insert(cid);
                        }
                    }
                    for cid in changed_chats {
                        s.push_event(CoreEvent::MessagesUpdated { chat_id: cid });
                    }
                    s.push_event(CoreEvent::ChatsUpdated);
                }
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_MESSAGES_SYNCHED_ACK,
                        ack_seq,
                        0,
                        &encode_messages_synched_ack(active_udid, &ack_read, &ack_del),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 137: read={} del={} -> TX 128 ok={ack_ok}",
                        ack_read.len(),
                        ack_del.len()
                    ),
                );
            } else {
                trace_log(shared, &format!("DECODE 137: err len={}", body.len()));
            }
            None
        }

        // UpdateSelfUserDetails (161) -> update local account display_name & ACK 162
        OP_UPDATE_SELF_USER_DETAILS => {
            if let Ok(upd) = UpdateSelfUserDetailsMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_UPDATE_SELF_USER_DETAILS_ACK,
                        ack_seq,
                        0,
                        &encode_update_self_user_details_ack(active_udid, upd.token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!("DECODE 161: tok={} -> TX 162 ok={ack_ok}", upd.token),
                );
                if !upd.display_name.trim().is_empty() || !upd.download_id.trim().is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        if !upd.display_name.trim().is_empty() {
                            s.status.display_name = upd.display_name.trim().to_string();
                        }
                        if !upd.download_id.trim().is_empty() {
                            if s.status.avatar_download_id != upd.download_id.trim() {
                                s.status.avatar_download_id = upd.download_id.trim().to_string();
                                s.status.avatar_local_path.clear();
                            }
                        }
                        if let Ok(Some(mut acc)) = s.storage.load_account() {
                            acc.display_name = s.status.display_name.clone();
                            acc.avatar_download_id = s.status.avatar_download_id.clone();
                            acc.avatar_local_path = s.status.avatar_local_path.clone();
                            let _ = s.storage.save_account(&acc);
                        }
                        let st = s.status.state.clone();
                        let conn_ok = s.status.connected;
                        let err = s.status.last_error.clone();
                        s.set_state(&st, conn_ok, &err);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 161: err len={}", body.len()));
            }
            None
        }

        // SyncActionOnPG (213) -> ACK 214
        OP_SYNC_ACTION_ON_PG => {
            if let Ok(act) = SyncActionOnPgMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_SYNC_ACTION_ON_PG_ACK,
                        ack_seq,
                        0,
                        &encode_sync_action_on_pg_ack(active_udid, act.action_token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 213: gid={} msg_tok={} act_tok={} act={} -> TX 214 ok={ack_ok}",
                        act.group_id, act.message_token, act.action_token, act.client_action
                    ),
                );
            } else {
                trace_log(shared, &format!("DECODE 213: err len={}", body.len()));
            }
            None
        }

        // PGMessageReceived (222) — community/channel message -> advance last_pg_token, ACK 76, save message
        OP_PG_MESSAGE_RECEIVED => {
            if let Ok(pg) = PgMessageReceivedMsg::decode(body) {
                let msg = pg.base;
                let ack_seq = sn.alloc_seq();
                let _ = sn
                    .send_packet(
                        OP_MESSAGE_RECEIVED_ACK,
                        ack_seq,
                        0,
                        &encode_message_received_ack(msg.message_token),
                    )
                    .await;
                let chat_id = format!("group:{}", msg.group_id);
                let ts = if msg.server_time > 0 {
                    msg.server_time as i64
                } else if msg.time_sent > 0 {
                    msg.time_sent as i64
                } else {
                    now_unix_millis() as i64
                };
                if let Ok(mut s) = shared.lock() {
                    if msg.message_token > 0 {
                        s.advance_pg_token(msg.message_token);
                    }
                    let my_phone = s.status.phone_number.clone();
                    let my_mid = s.status.member_id.clone();
                    let is_outgoing = same_phone_str(&msg.origin_phone_number, &my_phone)
                        || (!my_mid.is_empty() && msg.origin_phone_number == my_mid);
                    let fallback_sender = if !pg.sender_name.is_empty() {
                        pg.sender_name
                    } else {
                        msg.client_name.clone()
                    };
                    let sender_name = if is_outgoing {
                        "You".to_string()
                    } else {
                        s.storage
                            .resolve_display_name(&msg.origin_phone_number, &fallback_sender)
                    };
                    let mut thumb_path = String::new();
                    if !msg.thumbnail.is_empty() {
                        let _ = std::fs::create_dir_all(&s.media_dir);
                        let tp = s.media_dir.join(format!("thumb_{}.jpg", msg.message_token));
                        if std::fs::write(&tp, &msg.thumbnail).is_ok() {
                            thumb_path = tp.to_string_lossy().into_owned();
                        }
                    }
                    let group_title = msg.group_name.clone();
                    let _ = s.storage.upsert_chat(&ChatRecord {
                        id: chat_id.clone(),
                        is_group: true,
                        group_id: msg.group_id,
                        name: if !group_title.is_empty() {
                            group_title.clone()
                        } else {
                            format!("Community #{}", msg.group_id)
                        },
                        last_message_time: ts,
                        chat_type: 2,
                        ..Default::default()
                    });
                    let preview = crate::storage::message_preview_text(
                        msg.media_type,
                        &msg.text,
                        &msg.msg_info,
                    );
                    let was_inserted = s
                        .storage
                        .upsert_message(&MessageRecord {
                            token: msg.message_token,
                            seq: msg.message_seq,
                            chat_id: chat_id.clone(),
                            sender_id: msg.origin_phone_number,
                            sender_name: sender_name.clone(),
                            body: msg.text,
                            media_type: msg.media_type,
                            download_id: msg.download_id,
                            bucket: msg.bucket_name,
                            timestamp: ts,
                            is_outgoing,
                            status: 2,
                            thumb_path,
                            msg_info: msg.msg_info,
                            lat: msg.lat,
                            lon: msg.lon,
                            duration: msg.duration,
                            ..Default::default()
                        })
                        .unwrap_or(false);
                    if s.should_notify_incoming(was_inserted, is_outgoing, ts) {
                        let notif_sender = if !group_title.is_empty() {
                            format!("{group_title} · {sender_name}")
                        } else {
                            sender_name
                        };
                        s.push_event(CoreEvent::IncomingMessageNotification {
                            chat_id: chat_id.clone(),
                            sender_name: notif_sender,
                            preview,
                        });
                    }
                    s.push_event(CoreEvent::MessagesUpdated { chat_id });
                    s.push_event(CoreEvent::ChatsUpdated);
                }
            } else {
                trace_log(shared, &format!("DECODE 222: err len={}", body.len()));
            }
            None
        }

        // PGChangeReceived (223) — community/channel metadata change -> advance last_pg_token & ACK 115
        OP_PG_CHANGE_RECEIVED => {
            if let Ok(ch) = PgChangeReceivedMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_GROUP_CHANGED_ACK,
                        ack_seq,
                        0,
                        &encode_group_changed_ack(ch.group_id, ch.token, 0),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 223: gid={} tok={} rev={} type={} watchers={} -> TX 115 ok={ack_ok}",
                        ch.group_id, ch.token, ch.revision, ch.msg_type, ch.num_watchers
                    ),
                );
                if let Ok(mut s) = shared.lock() {
                    if ch.token > 0 {
                        s.advance_pg_token(ch.token);
                    }
                    if ch.group_id > 0 && (!ch.group_name.is_empty() || !ch.icon_download_id.is_empty()) {
                        let _ = s.storage.upsert_chat(&ChatRecord {
                            id: format!("group:{}", ch.group_id),
                            is_group: true,
                            group_id: ch.group_id,
                            name: ch.group_name,
                            avatar_download_id: ch.icon_download_id,
                            member_count: ch.num_watchers as i64,
                            chat_type: 2,
                            ..Default::default()
                        });
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 223: err len={}", body.len()));
            }
            None
        }

        // SecondaryContactShared (342) -> safe contact merge
        OP_SECONDARY_CONTACT_SHARED => {
            if let Ok(sc) = SecondaryContactSharedMsg::decode(body) {
                if !sc.phone_number.is_empty() || !sc.mid.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.upsert_contact(&ContactRecord {
                            id: if !sc.phone_number.is_empty() {
                                sc.phone_number.clone()
                            } else {
                                sc.mid.clone()
                            },
                            phone_number: sc.phone_number,
                            member_id: sc.mid,
                            name: sc.name,
                            avatar_download_id: sc.download_id,
                            ..Default::default()
                        });
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            }
            None
        }

        // SendBannerToClient (369) -> ACK 370 (MessageToken + Status=0)
        OP_SEND_BANNER_TO_CLIENT => {
            if let Ok(b) = SendBannerToClientMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_SEND_BANNER_TO_CLIENT_ACK,
                        ack_seq,
                        0,
                        &encode_send_banner_to_client_ack(b.message_token, 0),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!("DECODE 369: tok={} -> TX 370 ok={ack_ok}", b.message_token),
                );
            }
            None
        }

        // AddressBookDeltaUpdateV2 (423) -> authoritative phonebook delta + ACK 281
        OP_ADDRESS_BOOK_DELTA_UPDATE_V2 => {
            if let Ok(ab) = AddressBookDeltaUpdateV2Msg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_ADDRESS_BOOK_DELTA_UPDATE_ACK,
                        ack_seq,
                        0,
                        &encode_address_book_delta_update_ack(
                            active_udid,
                            ab.message_token,
                            1,
                            ab.revision,
                        ),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 423: rev={} contacts={} tok={} -> TX 281 ok={ack_ok}",
                        ab.revision,
                        ab.contacts.len(),
                        ab.message_token
                    ),
                );
                if !ab.contacts.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.begin_transaction();
                        for c in &ab.contacts {
                            if c.deleted {
                                let key = if !c.phone_number.is_empty() {
                                    &c.phone_number
                                } else {
                                    &c.mid
                                };
                                let _ = s.storage.delete_contact_by_phone_or_mid(key);
                            } else {
                                let _ = s.storage.upsert_phonebook_contact(&ContactRecord {
                                    id: if !c.phone_number.is_empty() {
                                        c.phone_number.clone()
                                    } else {
                                        c.mid.clone()
                                    },
                                    phone_number: c.phone_number.clone(),
                                    member_id: c.mid.clone(),
                                    name: c.client_name.clone(),
                                    avatar_download_id: c.download_id.clone(),
                                    ..Default::default()
                                });
                            }
                        }
                        let _ = s.storage.commit_transaction();
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 423: err len={}", body.len()));
            }
            None
        }

        // SecretChatReceivedEvent (480) -> ACK 481
        OP_SECRET_CHAT_RECEIVED_EVENT => {
            if let Ok(ev) = SecretChatReceivedEventMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_SECRET_CHAT_RECEIVED_EVENT_ACK,
                        ack_seq,
                        0,
                        &encode_secret_chat_received_event_ack(ev.token, ev.flags as u16),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 480: gid={} tok={} ev={} -> TX 481 ok={ack_ok}",
                        ev.group_id, ev.token, ev.event_type
                    ),
                );
            }
            None
        }

        // RecvInternalMsg (711) -> ACK 712
        OP_RECV_INTERNAL_MSG => {
            if let Ok(im) = RecvInternalMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_RECV_INTERNAL_MSG_ACK,
                        ack_seq,
                        0,
                        &encode_recv_internal_msg_ack(im.token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!(
                        "DECODE 711: tok={} src_cid={} -> TX 712 ok={ack_ok}",
                        im.token, im.src_cid
                    ),
                );
            }
            None
        }

        // SecureSecondaryRegistrationFailure (722)
        OP_SECURE_SECONDARY_REGISTRATION_FAILURE => {
            trace_log(shared, &format!("DECODE 722: len={}", body.len()));
            if let Ok(mut s) = shared.lock() {
                if !s.status.activated {
                    s.set_state(
                        "error",
                        false,
                        "Secondary device registration rejected by primary phone",
                    );
                }
            }
            None
        }

        // GetBlockListReply (827) -> sync blocked contacts
        OP_GET_BLOCK_LIST_REPLY => {
            if let Ok(bl) = GetBlockListReplyMsg::decode(body) {
                if bl.status == 0 && !bl.blocked_numbers.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        for num in &bl.blocked_numbers {
                            let _ = s.storage.set_contact_blocked(num, true);
                        }
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            } else {
                trace_log(shared, &format!("DECODE 827: err len={}", body.len()));
            }
            None
        }

        // ConvertEMIDsReply (833) -> link EMIDs/MIDs onto existing contacts
        OP_CONVERT_EMIDS_REPLY => {
            if let Ok(rep) = ConvertEmidsReplyMsg::decode(body) {
                if rep.status == 0 && !rep.mappings.is_empty() {
                    if let Ok(mut s) = shared.lock() {
                        let _ = s.storage.begin_transaction();
                        for (a, b) in &rep.mappings {
                            let _ = s.storage.upsert_contact(&ContactRecord {
                                id: a.clone(),
                                member_id: b.clone(),
                                ..Default::default()
                            });
                        }
                        let _ = s.storage.commit_transaction();
                        s.push_event(CoreEvent::ChatsUpdated);
                    }
                }
            }
            None
        }

        // SendAgainMessages (847) -> ACK 848
        OP_SEND_AGAIN_MESSAGES => {
            if let Ok(sa) = SendAgainMessagesMsg::decode(body) {
                let ack_seq = sn.alloc_seq();
                let ack_ok = sn
                    .send_packet(
                        OP_SEND_AGAIN_MESSAGES_ACK,
                        ack_seq,
                        0,
                        &encode_send_again_messages_ack(sa.token),
                    )
                    .await
                    .is_ok();
                trace_log(
                    shared,
                    &format!("DECODE 847: tok={} -> TX 848 ok={ack_ok}", sa.token),
                );
            }
            None
        }

        // UnregisteredNumber (59)
        OP_UNREGISTERED_NUMBER => {
            if let Ok(unreg) = UnregisteredNumberMsg::decode(body) {
                trace_log(
                    shared,
                    &format!("DECODE 59: has_phone={}", !unreg.phone_number.is_empty()),
                );
            }
            None
        }

        // DisconnectNotification (5): server requests reconnect
        OP_DISCONNECT_NOTIFICATION => {
            trace_log(
                shared,
                &format!("DECODE 5: DisconnectNotification len={}", body.len()),
            );
            if let Ok(mut s) = shared.lock() {
                if s.status.activated {
                    s.set_state("connecting", false, "");
                }
            }
            Some(IncomingAction::DisconnectReconnect)
        }

        // SecondaryUnregisteredNotify (191): device was unlinked from primary phone -> reset session
        OP_SECONDARY_UNREGISTERED_NOTIFY => {
            trace_log(
                shared,
                &format!("DECODE 191: SecondaryUnregisteredNotify len={}", body.len()),
            );
            if let Ok(mut s) = shared.lock() {
                let _ = s.storage.clear_account();
                s.e2ee = E2eeState::default();
                let path = s.e2ee_path.clone();
                s.e2ee.save(&path);
                s.status.activated = false;
                s.status.phone_number.clear();
                s.status.member_id.clear();
                s.status.display_name.clear();
                s.status.avatar_download_id.clear();
                s.status.avatar_local_path.clear();
                s.status.qr_uri.clear();
                s.set_state("logged_out", false, "Device was unlinked from your phone");
                s.push_event(CoreEvent::Error {
                    message: "Device was unlinked from your phone. Please scan the QR code again."
                        .to_string(),
                });
            }
            Some(IncomingAction::UnlinkedLogout)
        }

        op => {
            if let Some(name) = non_call_opcode_name(op) {
                // Known non-call reply/control opcode registered in Viber.exe 29.9.2
                trace_log(shared, &format!("HANDLED {op} ({name}) len={}", body.len()));
            }
            None
        }
    }
}

async fn save_decrypted_peer_306(
    shared: &Arc<Mutex<SharedState>>,
    sn: &mut SnConnection,
    msg: &End2EndRecvSecureMsg,
    pt: &[u8],
    thumb: &[u8],
) {
    let ack_seq = sn.alloc_seq();
    let _ = sn
        .send_packet(
            OP_MESSAGE_RECEIVED_ACK,
            ack_seq,
            0,
            &encode_message_received_ack(msg.message_token),
        )
        .await;
    let inner = SecureGroupInnerPlaintext::decode(pt);
    let enc_params_hex = inner.enc_params_hex();
    let is_own_echo = (msg.flags & 0x10) != 0;
    let ts = if inner.time_sent_ms > 0 {
        inner.time_sent_ms as i64
    } else if msg.server_time > 0 {
        msg.server_time as i64
    } else {
        now_unix_millis() as i64
    };

    if let Ok(mut s) = shared.lock() {
        let my_phone = s.status.phone_number.clone();
        let my_mid = s.status.member_id.clone();
        let is_outgoing = is_own_echo
            || same_phone_str(&msg.origin_phone_number, &my_phone)
            || (!my_mid.is_empty()
                && (msg.origin_phone_number == my_mid || msg.peer_emid == my_mid));
        let chat_id = s
            .storage
            .resolve_peer_chat_id(&msg.origin_phone_number, &msg.peer_emid);
        if !is_outgoing
            && !msg.client_name.is_empty()
            && !crate::storage::is_business_peer_id(&msg.origin_phone_number)
        {
            let _ = s.storage.upsert_contact(&ContactRecord {
                id: msg.origin_phone_number.clone(),
                phone_number: msg.origin_phone_number.clone(),
                member_id: msg.peer_emid.clone(),
                name: msg.client_name.clone(),
                ..Default::default()
            });
        }
        let peer_name = s
            .storage
            .resolve_display_name(&msg.origin_phone_number, &msg.client_name);
        let sender_name = if is_outgoing {
            "You".to_string()
        } else {
            peer_name.clone()
        };
        let mut thumb_path = String::new();
        if !thumb.is_empty() {
            let _ = std::fs::create_dir_all(&s.media_dir);
            let tp = s.media_dir.join(format!("thumb_{}.jpg", msg.message_token));
            if std::fs::write(&tp, thumb).is_ok() {
                thumb_path = tp.to_string_lossy().into_owned();
            }
        }
        let _ = s.storage.upsert_chat(&ChatRecord {
            id: chat_id.clone(),
            is_group: false,
            group_id: 0,
            peer_number: if !msg.origin_phone_number.is_empty() {
                msg.origin_phone_number.clone()
            } else {
                msg.peer_emid.clone()
            },
            name: if is_outgoing { String::new() } else { peer_name },
            last_message_time: ts,
            member_count: 2,
            chat_type: 0,
            ..Default::default()
        });
        let preview = crate::storage::message_preview_text(
            msg.media_type,
            &inner.text,
            &inner.msg_info,
        );
        let was_inserted = s
            .storage
            .upsert_message(&MessageRecord {
                token: msg.message_token,
                seq: msg.message_seq,
                chat_id: chat_id.clone(),
                sender_id: if is_outgoing {
                    my_phone
                } else {
                    msg.origin_phone_number.clone()
                },
                sender_name: sender_name.clone(),
                body: inner.text,
                media_type: msg.media_type,
                download_id: msg.download_id.clone(),
                bucket: msg.bucket_name.clone(),
                timestamp: ts,
                is_outgoing,
                status: 2,
                thumb_path,
                enc_params_hex: enc_params_hex.clone(),
                msg_info: inner.msg_info,
                lat: inner.lat,
                lon: inner.lon,
                duration: inner.duration,
                ..Default::default()
            })
            .unwrap_or(false);
        if s.should_notify_incoming(was_inserted, is_outgoing, ts) {
            s.push_event(CoreEvent::IncomingMessageNotification {
                chat_id: chat_id.clone(),
                sender_name,
                preview,
            });
        }
        s.push_event(CoreEvent::MessagesUpdated { chat_id });
        s.push_event(CoreEvent::ChatsUpdated);
    }
    trace_log(
        shared,
        &format!(
            "DECODE 306 OK: cid={} tok={} mt={} pt_len={} thumb_len={} has_dl={} has_enc={} own_echo={}",
            msg.sender_cid,
            msg.message_token,
            msg.media_type,
            pt.len(),
            thumb.len(),
            !msg.download_id.is_empty(),
            !enc_params_hex.is_empty(),
            is_own_echo,
        ),
    );
}

async fn save_decrypted_group_312(
    shared: &Arc<Mutex<SharedState>>,
    sn: &mut SnConnection,
    msg: &End2EndRecvSecureGroupMsg,
    pt: &[u8],
    thumb: &[u8],
) {
    let ack_seq = sn.alloc_seq();
    let _ = sn
        .send_packet(
            OP_MESSAGE_RECEIVED_ACK,
            ack_seq,
            0,
            &encode_message_received_ack_with_status(msg.message_token, 0),
        )
        .await;
    let inner = SecureGroupInnerPlaintext::decode(pt);
    let enc_params_hex = inner.enc_params_hex();
    let chat_id = format!("group:{}", msg.group_id);
    let ts = if inner.time_sent_ms > 0 {
        inner.time_sent_ms as i64
    } else if msg.time_sent > 0 {
        msg.time_sent as i64
    } else if msg.server_time > 0 {
        msg.server_time as i64
    } else {
        now_unix_millis() as i64
    };
    if let Ok(mut s) = shared.lock() {
        let my_phone = s.status.phone_number.clone();
        let my_mid = s.status.member_id.clone();
        let existing_chat_type = s.storage.get_chat_type(&chat_id);
        let is_my_notes =
            existing_chat_type == Some(4) || inner.msg_info.contains("\"checkedToken\"");
        let is_self_sender = same_phone_str(&msg.sender_mid, &my_phone)
            || (!my_mid.is_empty() && msg.sender_mid == my_mid);
        let is_outgoing = is_my_notes || is_self_sender;
        let sender_name = if is_outgoing {
            "You".to_string()
        } else {
            s.storage
                .resolve_display_name(&msg.sender_mid, &msg.client_name)
        };
        let mut thumb_path = String::new();
        if !thumb.is_empty() {
            let _ = std::fs::create_dir_all(&s.media_dir);
            let tp = s.media_dir.join(format!("thumb_{}.jpg", msg.message_token));
            if std::fs::write(&tp, thumb).is_ok() {
                thumb_path = tp.to_string_lossy().into_owned();
            }
        }
        let preview = crate::storage::message_preview_text(
            msg.media_type,
            &inner.text,
            &inner.msg_info,
        );
        let was_inserted = s
            .storage
            .upsert_message(&MessageRecord {
                token: msg.message_token,
                seq: msg.message_seq,
                chat_id: chat_id.clone(),
                sender_id: msg.sender_mid.clone(),
                sender_name: sender_name.clone(),
                body: inner.text,
                media_type: msg.media_type,
                download_id: msg.download_id.clone(),
                bucket: msg.bucket_name.clone(),
                timestamp: ts,
                is_outgoing,
                status: 2,
                thumb_path,
                enc_params_hex: enc_params_hex.clone(),
                msg_info: inner.msg_info,
                lat: inner.lat,
                lon: inner.lon,
                duration: inner.duration,
                ..Default::default()
            })
            .unwrap_or(false);
        if s.should_notify_incoming(was_inserted, is_outgoing, ts) {
            s.push_event(CoreEvent::IncomingMessageNotification {
                chat_id: chat_id.clone(),
                sender_name,
                preview,
            });
        }
        s.push_event(CoreEvent::MessagesUpdated { chat_id });
        s.push_event(CoreEvent::ChatsUpdated);
    }
    trace_log(
        shared,
        &format!(
            "DECODE 312 OK: gid={} tok={} cnt={} pt_len={} thumb_len={} has_enc={}",
            msg.group_id,
            msg.message_token,
            msg.group_ratchet_counter,
            pt.len(),
            thumb.len(),
            !enc_params_hex.is_empty(),
        ),
    );
}

fn resolve_outgoing_peer(shared: &Arc<Mutex<SharedState>>, chat_id: &str) -> String {
    let raw_peer = chat_id.trim_start_matches("peer:");
    let resolved_peer = if raw_peer.ends_with('=') {
        shared
            .lock()
            .ok()
            .and_then(|s| s.storage.resolve_phone_by_mid(raw_peer))
            .unwrap_or_else(|| raw_peer.to_string())
    } else {
        raw_peer.to_string()
    };
    if !resolved_peer.starts_with('+')
        && resolved_peer.len() >= 7
        && resolved_peer.bytes().all(|b| b.is_ascii_digit())
    {
        format!("+{resolved_peer}")
    } else {
        resolved_peer
    }
}

fn extract_first_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';' | '"' | '\''));
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            if trimmed.len() >= 12 {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn is_known_media_magic(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    bytes.starts_with(&[0xFF, 0xD8, 0xFF]) // JPEG
        || bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) // PNG
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")) // WebP
        || bytes.starts_with(b"GIF8") // GIF
        || bytes.get(4..8) == Some(b"ftyp") // MP4 / M4A
        || bytes.starts_with(b"%PDF") // PDF
        || bytes.starts_with(b"PK\x03\x04") // ZIP / DOCX
}

fn detect_media_extension(bytes: &[u8], media_type: u8, is_photo: bool) -> &'static str {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "png"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else if bytes.get(4..8) == Some(b"ftyp") {
        if media_type == 2 || media_type == 9 {
            "m4a"
        } else {
            "mp4"
        }
    } else if bytes.starts_with(b"%PDF") {
        "pdf"
    } else if media_type == 3 {
        "mp4"
    } else if media_type == 2 || media_type == 9 {
        "m4a"
    } else if is_photo || media_type == 1 {
        "jpg"
    } else {
        "bin"
    }
}

fn parse_enc_params_hex(enc_hex: &str) -> Option<([u8; 16], [u8; 16])> {
    if enc_hex.len() < 64 {
        return None;
    }
    let raw = hex::decode(enc_hex).ok()?;
    if raw.len() < 32 {
        return None;
    }
    let mut key = [0u8; 16];
    let mut tag = [0u8; 16];
    key.copy_from_slice(&raw[0..16]);
    tag.copy_from_slice(&raw[16..32]);
    if key.iter().all(|&b| b == 0) {
        return None;
    }
    Some((key, tag))
}

fn same_phone_str(a: &str, b: &str) -> bool {
    let na: String = a.chars().filter(|c| c.is_ascii_digit()).collect();
    let nb: String = b.chars().filter(|c| c.is_ascii_digit()).collect();
    !na.is_empty() && na == nb
}

/// Decodes an image and builds a proportional JPEG thumbnail that stays strictly within
/// Viber SN's inline `Thumbnail` byte budget (SN returns `status=4 THUMBNAIL_SIZE_TOO_BIG`
/// above ~10 KB), preserving the exact aspect ratio so mobile previews are not square-cropped.
fn build_viber_image_preview(raw_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use image::codecs::jpeg::JpegEncoder;
    use image::imageops::FilterType;
    use image::{GenericImageView, Rgb, RgbImage};

    const TARGET_MAX_BYTES: usize = 8 * 1024;
    const HARD_MAX_BYTES: usize = 9 * 1024;

    let img = image::load_from_memory(raw_bytes).ok()?;
    let (orig_w, orig_h) = img.dimensions();
    if orig_w == 0 || orig_h == 0 {
        return None;
    }

    let steps: &[(u32, u32, u8)] = &[
        (400, 600, 65),
        (360, 540, 55),
        (300, 450, 45),
        (240, 360, 38),
        (180, 270, 30),
        (140, 210, 25),
    ];
    let mut best_thumb = Vec::new();

    for &(cap_w, cap_h, q) in steps {
        let max_w = orig_w.min(cap_w);
        let max_h = orig_h.min(cap_h);
        let resized = if orig_w > max_w || orig_h > max_h {
            img.resize(max_w, max_h, FilterType::Triangle)
        } else {
            img.clone()
        };
        let rgba = resized.to_rgba8();
        let (rw, rh) = rgba.dimensions();
        let mut rgb = RgbImage::new(rw, rh);
        for (x, y, px) in rgba.enumerate_pixels() {
            let a = px[3] as u16;
            let inv = 255 - a;
            let r = ((px[0] as u16 * a + 255 * inv) / 255) as u8;
            let g = ((px[1] as u16 * a + 255 * inv) / 255) as u8;
            let b = ((px[2] as u16 * a + 255 * inv) / 255) as u8;
            rgb.put_pixel(x, y, Rgb([r, g, b]));
        }
        let mut buf = Vec::new();
        let mut enc = JpegEncoder::new_with_quality(&mut buf, q);
        if enc.encode_image(&rgb).is_ok() && !buf.is_empty() {
            best_thumb = buf;
            if best_thumb.len() <= TARGET_MAX_BYTES {
                break;
            }
        }
    }
    if best_thumb.len() > HARD_MAX_BYTES {
        best_thumb.clear();
    }
    Some((orig_w, orig_h, best_thumb))
}

/// Resolves brand names and logos for `peer:External:<app_id>` business chats:
/// 1. Sends `OP_GET_APP_DETAILS (398)` on SN for unresolved names (covers newest services).
/// 2. In the background, downloads `content.cdn.viber.com/apps/apps.json` and official brand
///    icons (`content.cdn.viber.com/apps/icons/360x280/<id>/icon.png`).
async fn trigger_business_app_enrichment(
    shared: &Arc<Mutex<SharedState>>,
    sn: &mut SnConnection,
    active_udid: &[u8; 20],
) {
    let (unresolved, media_dir) = {
        let Ok(s) = shared.lock() else {
            return;
        };
        (s.storage.list_unresolved_external_chats(), s.media_dir.clone())
    };
    if unresolved.is_empty() {
        return;
    }

    // 1. Query Viber SN via OP 398 (CGetAppDetailsMsg) for chats still named `External:<id>`
    let need_name_ids: Vec<u32> = unresolved
        .iter()
        .filter(|(_, _, needs_name, _)| *needs_name)
        .map(|(_, app_id, _, _)| *app_id)
        .collect();
    for chunk in need_name_ids.chunks(50) {
        let seq = sn.alloc_seq();
        let body = encode_get_app_details(active_udid, chunk, seq);
        let ok = sn.send_packet(OP_GET_APP_DETAILS, seq, 0, &body).await.is_ok();
        trace_log(
            shared,
            &format!("TX 398 (GetAppDetails): count={} seq={} ok={ok}", chunk.len(), seq),
        );
    }

    // 2. Background HTTP fetch: apps.json catalog + official 360x280 brand icons
    let shared_bg = Arc::clone(shared);
    tokio::spawn(async move {
        let Ok(api) = WebApiClient::new() else {
            return;
        };
        let need_any_name = unresolved.iter().any(|(_, _, n, _)| *n);
        let catalog = if need_any_name {
            api.fetch_viber_apps_catalog().await.unwrap_or_default()
        } else {
            HashMap::new()
        };
        let _ = std::fs::create_dir_all(&media_dir);
        let mut any_changed = false;
        for (_, app_id, needs_name, needs_icon) in unresolved {
            let brand = if needs_name {
                catalog.get(&app_id).cloned().unwrap_or_default()
            } else {
                String::new()
            };
            let mut icon_path_str = String::new();
            if needs_icon {
                let dest = media_dir.join(format!("biz_icon_{app_id}.png"));
                if dest.exists() {
                    icon_path_str = dest.to_string_lossy().into_owned();
                } else if let Ok(bytes) = api.download_business_app_icon(app_id).await {
                    if std::fs::write(&dest, &bytes).is_ok() {
                        icon_path_str = dest.to_string_lossy().into_owned();
                    }
                }
            }
            if !brand.is_empty() || !icon_path_str.is_empty() {
                if let Ok(s) = shared_bg.lock() {
                    if let Ok(true) =
                        s.storage
                            .apply_business_app_metadata(app_id, &brand, &icon_path_str)
                    {
                        any_changed = true;
                    }
                }
            }
        }
        if any_changed {
            if let Ok(mut s) = shared_bg.lock() {
                s.push_event(CoreEvent::ChatsUpdated);
            }
        }
    });
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn wide_image_preview_preserves_aspect_ratio_within_sn_budget() {
        let mut img = image::RgbImage::new(1200, 400);
        // High-frequency pseudo-random noise pattern (worst case for JPEG size)
        let mut state: u32 = 0x1234_5678;
        for px in img.pixels_mut() {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = (state >> 24) as u8;
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let g = (state >> 24) as u8;
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let b = (state >> 24) as u8;
            *px = image::Rgb([r, g, b]);
        }
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .expect("encode png");

        let (orig_w, orig_h, thumb) =
            build_viber_image_preview(&png_bytes).expect("build preview");
        assert_eq!((orig_w, orig_h), (1200, 400));
        assert!(!thumb.is_empty());
        assert!(thumb.len() <= 8 * 1024, "thumb len {} > 8KB", thumb.len());

        let decoded_thumb = image::load_from_memory(&thumb).expect("decode jpeg thumb");
        let ratio = decoded_thumb.width() as f64 / decoded_thumb.height() as f64;
        assert!((ratio - 3.0).abs() < 0.1, "expected ~3:1 ratio, got {ratio}");
    }

    #[test]
    fn same_phone_str_normalizes_plus() {
        assert!(same_phone_str("+375291112233", "375291112233"));
        assert!(!same_phone_str("+375291112233", "+375291112234"));
        assert!(!same_phone_str("", ""));
    }

    #[test]
    fn startup_backlog_notifications_are_suppressed() {
        let dir = std::env::temp_dir().join(format!(
            "vitter_engine_notif_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let storage = Storage::open(&dir.join("test.db")).unwrap();
        let now_ms = now_unix_millis() as i64;
        let mut s = SharedState {
            status: EngineStatus {
                state: "ready".into(),
                connected: true,
                activated: true,
                phone_number: String::new(),
                member_id: String::new(),
                display_name: String::new(),
                avatar_download_id: String::new(),
                avatar_local_path: String::new(),
                qr_uri: String::new(),
                last_error: String::new(),
                needs_metadata_resync: false,
            },
            events: Arc::new(Mutex::new(VecDeque::new())),
            storage,
            db_path: dir.join("test.db"),
            media_dir: dir.join("media"),
            e2ee_path: dir.join("e2ee.json"),
            e2ee: E2eeState::default(),
            download_url: String::new(),
            last_pg_token: 0,
            initial_backlog_done: false,
            connected_at_ms: now_ms,
            last_sync_request_ts: 0,
            sync_history_in_flight: false,
            in_flight_downloads: HashSet::new(),
            pending_306: Vec::new(),
            failed_306_counts: HashMap::new(),
            pending_312: Vec::new(),
            failed_312_counts: HashMap::new(),
        };

        // During initial backlog (before OP 134): suppressed even for a brand-new message
        assert!(!s.should_notify_incoming(true, false, now_ms));
        // After OP 134:
        s.initial_backlog_done = true;
        // Brand-new recent incoming message -> notify!
        assert!(s.should_notify_incoming(true, false, now_ms));
        // Old offline message (>60s older than connect time) -> suppressed!
        assert!(!s.should_notify_incoming(true, false, now_ms - 120_000));
        // Redelivered duplicate token (was_inserted=false) -> suppressed!
        assert!(!s.should_notify_incoming(false, false, now_ms));
        // Outgoing echo -> suppressed!
        assert!(!s.should_notify_incoming(true, true, now_ms));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
