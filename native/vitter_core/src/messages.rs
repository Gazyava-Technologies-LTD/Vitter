//! Wire encoders and decoders for Viber SN protocol messages (v29.9.2 / protocol_ver = 51).
//!
//! Every field order and primitive size matches `Viber.exe` 29.9.2 (`SimpleRTTI` + hand-coded parsers).

use std::time::{SystemTime, UNIX_EPOCH};

use crate::codec::{CodecError, Reader, Writer};
use crate::web_api::{current_os_name, current_os_version, PROTOCOL_VERSION, VIBER_DESKTOP_VERSION};

// ---- Opcodes ----
pub const OP_LOGIN_REPLY: u16 = 2;
pub const OP_KEEP_ALIVE: u16 = 6;
pub const OP_KEEP_ALIVE_REPLY: u16 = 7;
pub const OP_USER_IS_TYPING: u16 = 42;
pub const OP_SEND_USER_IS_TYPING: u16 = 43;
pub const OP_SEND_MESSAGE: u16 = 73;
pub const OP_SEND_MESSAGE_REPLY: u16 = 74;
pub const OP_MESSAGE_RECEIVED: u16 = 75;
pub const OP_MESSAGE_RECEIVED_ACK: u16 = 76;
pub const OP_MESSAGE_DELIVERED: u16 = 85;
pub const OP_MESSAGE_DELIVERED_ACK: u16 = 86;
pub const OP_SECURE_LOGIN: u16 = 89;
pub const OP_LOGIN_CHALLENGE: u16 = 90;
pub const OP_LOGIN_RESPONSE: u16 = 91;
pub const OP_LOGIN_DONE: u16 = 92;
pub const OP_CREATE_GROUP: u16 = 97;
pub const OP_CREATE_GROUP_REPLY: u16 = 98;
pub const OP_SEND_GROUP_MSG: u16 = 99;
pub const OP_GROUP_MESSAGE_RECEIVED: u16 = 101;
pub const OP_SEND_GROUP_USER_IS_TYPING: u16 = 102;
pub const OP_GROUP_USER_IS_TYPING: u16 = 103;
pub const OP_GET_GROUP_INFO: u16 = 104;
pub const OP_GET_GROUP_INFO_REPLY: u16 = 105;
pub const OP_GROUP_LEAVE: u16 = 108;
pub const OP_GROUP_CHANGED: u16 = 114;
pub const OP_GROUP_CHANGED_ACK: u16 = 115;
pub const OP_SYNC_GROUP: u16 = 129;
pub const OP_GET_RECENT_MESSAGES_REPLY: u16 = 134;
pub const OP_GROUP_SYNCHED: u16 = 138;
pub const OP_GROUP_SYNCHED_ACK: u16 = 131;
pub const OP_GET_LAST_ONLINE: u16 = 158;
pub const OP_GET_LAST_ONLINE_REPLY: u16 = 159;
pub const OP_SYNC_CONVERSATION: u16 = 163;
pub const OP_CONVERSATION_SYNCHED: u16 = 166;
pub const OP_CONVERSATION_SYNCHED_ACK: u16 = 167;
pub const OP_ADDRESS_BOOK_FOR_SECONDARY_ACK: u16 = 171;
pub const OP_RECOVER_GROUPS: u16 = 184;
pub const OP_RECOVER_GROUPS_REPLY: u16 = 185;
pub const OP_GROUP_ADD_MEMBERS: u16 = 204;
pub const OP_UPDATE_PUBLIC_GROUPS: u16 = 217;
pub const OP_UPDATE_BLOCK_LIST: u16 = 218;
pub const OP_CHANGE_GROUP_ATTRIBUTES: u16 = 220;
pub const OP_GET_PUBLIC_GROUP_INFO: u16 = 226;
pub const OP_GET_PUBLIC_GROUP_INFO_REPLY: u16 = 227;
pub const OP_SECURE_SECRET_SYNC_IND: u16 = 291;
pub const OP_SECURE_SECRET_SYNC_ACK: u16 = 292;
pub const OP_GROUP_REMOVE_MEMBERS: u16 = 295;
pub const OP_SECURE_ACTIVATION_CODE_RECEIVE: u16 = 296;
pub const OP_SECURE_ACTIVATION_CODE_ACK: u16 = 297;
pub const OP_SHARE_PREKEYS: u16 = 301;
pub const OP_END2END_RECV_START_SESSION: u16 = 305;
pub const OP_END2END_RECV_SECURE_MSG: u16 = 306;
pub const OP_END2END_RECV_SECURE_GROUP_MSG: u16 = 312;
pub const OP_SHARE_PREKEYS_REQUEST: u16 = 319;
pub const OP_END2END_RECV_START_SESSION_ACK: u16 = 324;
pub const OP_GROUP_MESSAGE_LIKE: u16 = 337;
pub const OP_GROUP_MESSAGE_LIKE_ACK: u16 = 338;
pub const OP_END2END_INITIATE_SECONDARY_SYNC: u16 = 350;
pub const OP_END2END_INITIATE_SECONDARY_SYNC_REPLY: u16 = 351;
pub const OP_DELETE_MESSAGE: u16 = 360;
pub const OP_DELETE_MESSAGE_REPLY: u16 = 361;
pub const OP_DELETED_MESSAGE: u16 = 362;
pub const OP_DELETED_MESSAGE_ACK: u16 = 363;
pub const OP_ADDRESS_BOOK_FOR_SECONDARY_V2: u16 = 410;
pub const OP_GET_USERS_DETAILS_V2: u16 = 412;
pub const OP_GET_USERS_DETAILS_V2_REPLY: u16 = 413;
pub const OP_RECOVER_GROUP_CHATS: u16 = 449;
pub const OP_RECOVER_GROUP_CHATS_REPLY: u16 = 450;
pub const OP_RECOVER_PUBLIC_ACCOUNTS: u16 = 451;
pub const OP_RECOVER_PUBLIC_ACCOUNTS_REPLY: u16 = 452;
pub const OP_SYNC_DATA_TO_MY_DEVICES: u16 = 483;
pub const OP_SYNC_DATA_TO_MY_DEVICES_REPLY_1: u16 = 484;
pub const OP_SYNC_DATA_TO_MY_DEVICES_REPLY_2: u16 = 485;
pub const OP_SYNC_DATA_TO_MY_DEVICES_REPLY_3: u16 = 486;
pub const OP_SEND_ACTION_TO_BOT: u16 = 515;
pub const OP_GET_DOWNLOAD_DETAILS: u16 = 528;
pub const OP_GET_DOWNLOAD_DETAILS_REPLY: u16 = 529;
pub const OP_GET_PERSONAL_DETAILS: u16 = 728;
pub const OP_GET_PERSONAL_DETAILS_REPLY: u16 = 729;
pub const OP_UPDATE_MUTE_GROUPS: u16 = 734;
pub const OP_CLIENT_TOKEN_REQUEST: u16 = 834;
pub const OP_CLIENT_TOKEN_REPLY: u16 = 835;

/// Desktop platform constants verified in `sub_14022E190` & `sub_141146DC0`.
pub const SYSTEM_TYPE_WINDOWS_DESKTOP: u16 = 4;
pub const SYSTEM_TYPE_MACOS_DESKTOP: u16 = 5;
pub const SYSTEM_TYPE_LINUX_DESKTOP: u16 = 6;
pub const DEFAULT_LOGIN_FLAGS: u8 = 6;
pub const DEFAULT_CLIENT_FLAGS: u64 = 0x2000;
/// `(patch + 10 * (minor + 10 * major)) | 0x3000` -> for `29.9.2` Viber uses `(0 + 10*(9 + 10*29)) | 0x3000 = 0x3BB0`.
pub const APP_VER_PACKED: u16 = 0x3BB0;
pub const DEFAULT_SYS_FEATURES: u32 = ((PROTOCOL_VERSION as u32) << 16) | 0x492;

pub fn current_system_type() -> u16 {
    if cfg!(target_os = "macos") {
        SYSTEM_TYPE_MACOS_DESKTOP
    } else if cfg!(target_os = "linux") {
        SYSTEM_TYPE_LINUX_DESKTOP
    } else {
        SYSTEM_TYPE_WINDOWS_DESKTOP
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn now_unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Normalizes a Viber wire timestamp (which may arrive in seconds, milliseconds, or microseconds)
/// to Unix milliseconds.
pub fn normalize_viber_ts_ms(raw: u64) -> u64 {
    if raw == 0 {
        0
    } else if raw >= 10_000_000_000_000 {
        raw / 1000
    } else if raw >= 1_000_000_000_000 {
        raw
    } else {
        raw.saturating_mul(1000)
    }
}

// =========================================================================
// Handshake Messages (89, 90, 91, 2)
// =========================================================================

/// `CKeepAliveMsg` (opcode 6, 45 bytes, `sub_14115E7B0` -> `sub_1411655B0` + `sub_141168850`).
pub fn encode_keep_alive() -> Vec<u8> {
    let mut w = Writer::new();
    // `sub_1411655B0` (18 bytes)
    w.write_u8(1); // network/active state
    w.write_u8(0);
    w.write_u64(now_unix_secs()); // timestamp in seconds
    w.write_u64(0);
    // `sub_14115E7B0` middle (3 bytes)
    w.write_u8(0);
    w.write_u16(0);
    // `sub_141168850` (20 bytes: 5x u32 stats)
    for _ in 0..5 {
        w.write_u32(0);
    }
    // `sub_14115E7B0` tail (4 bytes)
    w.write_u32(0);
    let bytes = w.into_bytes();
    debug_assert_eq!(bytes.len(), 45);
    bytes
}

/// `CSecureLoginMsg` (opcode 89, 84 bytes, verified against `Viber.exe` `sub_141149B80` + live trace).
pub fn encode_secure_login(cid: u32, udid: &[u8; 20], system_type: u16) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u32(cid);
    w.write_raw(udid);
    w.write_u8(7); // flags = 3 | 4 (desktop foreground + E2EE, `0x141149c2a..0x141149c44`)
    w.write_u32(0); // reconnect_counter
    w.write_raw(&[0u8; 32]); // reconnect_mac
    w.write_u16(PROTOCOL_VERSION); // offset 61: protocol_ver = 51
    w.write_u64(0); // offset 63: last_received_message_token (`sub_14132E9D0`)
    w.write_u16(system_type); // offset 71: system_type (4=Win, 5=Mac, 6=Linux)
    w.write_u8(1); // offset 73: network_type = WiFi/Ethernet
    w.write_u16(0); // offset 74: mcc
    w.write_u64(now_unix_millis()); // offset 76: client timestamp in milliseconds
    let bytes = w.into_bytes();
    debug_assert_eq!(bytes.len(), 84);
    bytes
}

/// `CLoginChallengeMsg` (opcode 90, `sub_141352430`).
#[derive(Debug, Clone)]
pub struct LoginChallengeMsg {
    pub ver_flags: u32,
    pub challenge: [u8; 32],
    pub server_ts1: u64,
}

impl LoginChallengeMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let ver_flags = r.read_u32()?;
        let challenge = r.read_fixed::<32>()?;
        // Optional ipv4(4) + ipv6(16) + port(2) + ts1(8) + ts2(8)
        let server_ts1 = if r.remaining() >= 30 {
            r.skip(22);
            r.read_u64_or_default()
        } else {
            0
        };
        Ok(Self {
            ver_flags,
            challenge,
            server_ts1,
        })
    }
}

/// Client capability tags sent by Viber Desktop 29.9.2 in `CLoginResponseMsg` (`sub_14109E960`).
pub const DESKTOP_CAPABILITIES: &[&str] = &[
    "AD", "AG", "AL", "AR", "BD", "BL", "BV", "BzMC", "BzMS", "BzS1", "BzSM", "CC", "CH", "CM",
    "CN", "CoAR", "CoCS", "CoCT", "CoDI", "CoMR", "CoNI", "CoNL", "CoRC", "CoTN", "CoTU", "D2",
    "D3", "D4", "DA", "DI", "DL", "EM", "GF", "HT", "IH", "L1", "M2", "MM", "MN", "O1", "ON",
    "P7", "P8", "PY", "RC", "RT", "SA", "SB", "SMA", "SN", "SSC", "TC",
];

/// `CLoginResponseMsg` (opcode 91, complete chain `sub_14115F9E0` -> `sub_141164170` +
/// `sub_141164D90` -> `sub_141168C50` -> `sub_14116E280` -> `sub_14116F370` -> `sub_14116F770`).
pub fn encode_login_response(
    udid: &[u8; 20],
    system_type: u16,
    mac: &[u8; 32],
    e2ee_identity_pub: &[u8; 32],
    e2ee_prekey_pair: &[u8; 64],
) -> Vec<u8> {
    let mut w = Writer::new();
    // Prefix (`sub_14115F9E0` -> `sub_141164170`):
    w.write_raw(udid);
    w.write_u16(PROTOCOL_VERSION);
    w.write_u16(system_type);
    w.write_u16(APP_VER_PACKED);
    w.write_u8(1); // v72 = 1

    // Base `sub_14116F770`:
    w.write_raw(mac);
    w.write_u8(DEFAULT_LOGIN_FLAGS); // v75 = 6 (2 | 4: desktop secondary + E2EE enabled)
    // device_info (`sub_141170560` -> `sub_141170400` -> `sub_141170290` -> `sub_14116FFD0`):
    w.write_u8(1); // network_type = 1
    w.write_string(""); // s1
    w.write_string(""); // s2
    w.write_string(VIBER_DESKTOP_VERSION); // s3 (viber version, e.g. "29.9.2")
    w.write_u16(0); // u16_val
    w.write_u8(0); // byte_val
    w.write_string(""); // s4
    w.write_string("Desktop"); // s5
    w.write_string(current_os_name()); // s6 (e.g. "Windows")
    w.write_string(current_os_version()); // s7 (e.g. "NT10.0")
    w.write_u32(0); // device_info tail u32 (`sub_14116FB50` +0x130)
    w.write_u64(0); // last_received_message_token (`sub_14116F770` +0x138, `sub_14132E9D0`)
    w.write_u32(DEFAULT_SYS_FEATURES); // sys_features (`sub_14116F770` +0x140 <- `[rdi+0x8d0]`)
    w.write_u16(0); // mcc (`sub_14116F770` +0x144)

    // `sub_14116F370`:
    w.write_u8(0);
    w.write_string("");

    // `sub_14116E280`:
    w.write_u16(4);
    w.write_u16(80);
    w.write_string("");

    // `sub_141168C50`: E2EE identity public key (32B) + flags/ver (u32=0) + prekey pair (64B) + capabilities
    w.write_raw(e2ee_identity_pub);
    w.write_u32(0);
    w.write_raw(e2ee_prekey_pair);
    w.write_u16(DESKTOP_CAPABILITIES.len() as u16);
    for cap in DESKTOP_CAPABILITIES {
        w.write_string(cap);
    }

    // `sub_141164D90`:
    w.write_u64(0);
    w.write_string("");

    // `sub_14115F9E0` tail:
    w.write_string("");

    w.into_bytes()
}

/// `CLoginReplyMsg` (opcode 2, 27 `SimpleRTTI` fields).
#[derive(Debug, Clone, Default)]
pub struct LoginReplyMsg {
    pub cid: u32,
    pub keep_alive_interval: u16,
    pub login_status: u16,
    pub encode_type: u16,
    pub random_buffer: Vec<u8>,
    pub vo_group: u8,
    pub flags: u8,
    pub new_number: String,
    pub encrypted_phone_number: String,
    pub download_url: String,
    pub download_photo_url: String,
    pub pg_encrypted_phone_number: String,
    pub member_id: String,
    pub encrypted_member_id: String,
    pub geo_country_code: String,
}

impl LoginReplyMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let cid = r.read_u32()?;
        let keep_alive_interval = r.read_u16()?;
        let login_status = r.read_u16()?;
        let encode_type = r.read_u16_or_default();
        let random_buffer = r.read_bytes_u16_or_default();
        let vo_group = r.read_u8_or_default();
        let flags = r.read_u8_or_default();
        let new_number = r.read_string_or_default();
        let encrypted_phone_number = r.read_string_or_default();
        // MediaUrlFormatters (6 strings)
        let download_url = r.read_string_or_default();
        let _unblocker_dl = r.read_string_or_default();
        let download_photo_url = r.read_string_or_default();
        let _unblocker_photo = r.read_string_or_default();
        let _download_pg = r.read_string_or_default();
        let _unblocker_pg = r.read_string_or_default();
        let pg_encrypted_phone_number = r.read_string_or_default();
        let _reserved = r.read_u16_or_default();
        let _ext_flags = r.read_u32_or_default();
        let _suggest_upgrade = r.read_u16_or_default();
        let _recommended_ver = r.read_u32_or_default();
        let member_id = r.read_string_or_default();
        let _client_cfg = r.read_string_or_default();
        let _spammer_block = r.read_string_or_default();
        let _has_desktop = r.read_i8_or_default();
        let _viber_id_ver = r.read_u32_or_default();
        let encrypted_member_id = r.read_string_or_default();
        let _vln_sub = r.read_i8_or_default();
        // myNotesIds: ArrayU32<u64>
        if r.remaining() >= 4 {
            let count = r.read_u32_or_default() as usize;
            if count < 4096 && r.remaining() >= count * 8 {
                r.skip(count * 8);
            }
        }
        let geo_country_code = r.read_string_or_default();

        Ok(Self {
            cid,
            keep_alive_interval,
            login_status,
            encode_type,
            random_buffer,
            vo_group,
            flags,
            new_number,
            encrypted_phone_number,
            download_url,
            download_photo_url,
            pg_encrypted_phone_number,
            member_id,
            encrypted_member_id,
            geo_country_code,
        })
    }
}

// =========================================================================
// Secondary QR Pairing (296, 297)
// =========================================================================

/// `CSecureActivationCodeReceiveMsg` (opcode 296, `sub_141358080`..`sub_14135D6D0`).
#[derive(Debug, Clone)]
pub struct SecureActivationCodeReceiveMsg {
    pub udid: [u8; 20],
    pub token: u64,
    pub encrypted_blob: Vec<u8>,
    pub plain_code: String,
    pub extra_str: String,
    pub country_code: String,
    pub phone_number: String,
}

impl SecureActivationCodeReceiveMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let udid = r.read_fixed::<20>()?;
        let token = r.read_u64()?;
        let encrypted_blob = r.read_bytes_u16()?;
        let plain_code = r.read_string_or_default();
        let extra_str = r.read_string_or_default();
        let country_code = r.read_string_or_default();
        let phone_number = r.read_string_or_default();
        Ok(Self {
            udid,
            token,
            encrypted_blob,
            plain_code,
            extra_str,
            country_code,
            phone_number,
        })
    }
}

/// Opcode 297 ACK (`sub_14112CE70`).
pub fn encode_activation_code_ack(token: u64) -> Vec<u8> {
    token.to_le_bytes().to_vec()
}

// =========================================================================
// Messaging (73, 74, 75, 76, 85, 86, 99, 101, 42, 43)
// =========================================================================

/// Extended options for `CSendMessageMsg` (73) and `CSendGroupMsg` (99).
#[derive(Debug, Clone, Default)]
pub struct SendMessageOptions<'a> {
    pub media_type: u8,
    pub object_id: u64,
    pub download_id: &'a str,
    pub bucket: &'a str,
    pub msg_info: &'a str,
    pub flags: u8,
    pub ex_flags: u64,
    pub lon: i32,
    pub lat: i32,
    pub duration: u32,
    pub thumbnail: &'a [u8],
    pub large_thumbnail: &'a [u8],
    pub chat_type: u16,
    pub replied_mid: &'a str,
    pub mentioned_mids: &'a [String],
    pub message_extra_data: &'a str,
}

/// `CSendMessageMsg` (opcode 73, verified 1:1 against `0x140269cf0` / `0x1411b65a0`).
pub fn encode_send_message_with_options(
    udid: &[u8; 20],
    to_number: &str,
    text: &str,
    seq: u32,
    opts: &SendMessageOptions<'_>,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string(to_number);
    w.write_string(text);
    w.write_u32(seq);
    w.write_u64(now_unix_millis());
    w.write_i32(opts.lon);
    w.write_i32(opts.lat);
    w.write_u8(opts.media_type);
    w.write_u64(opts.object_id); // ObjectID
    w.write_bytes_u16(opts.thumbnail);
    w.write_u8(opts.flags);
    w.write_bytes_u16(opts.large_thumbnail); // LargeThumbnail
    w.write_u32(opts.duration);
    w.write_u32(0); // UploadDuration
    w.write_string(opts.msg_info);
    w.write_string(opts.download_id);
    w.write_string(opts.bucket);
    w.write_u16(opts.chat_type);
    w.write_u32(0); // TimebombInSec
    w.write_u64(opts.ex_flags);
    w.write_u64(0); // ClientMediaType
    w.write_string(""); // MediaTypeExtraData
    w.write_string(opts.message_extra_data);
    w.write_string(""); // BusinessInfo
    w.into_bytes()
}

pub fn encode_send_message(
    udid: &[u8; 20],
    to_number: &str,
    text: &str,
    seq: u32,
    media_type: u8,
    download_id: &str,
    bucket: &str,
) -> Vec<u8> {
    encode_send_message_with_options(
        udid,
        to_number,
        text,
        seq,
        &SendMessageOptions {
            media_type,
            download_id,
            bucket,
            ..Default::default()
        },
    )
}

/// `CSendGroupMsg` (opcode 99, verified 1:1 against `0x1401fb730` / `0x1411b6900`).
pub fn encode_send_group_message_with_options(
    udid: &[u8; 20],
    group_id: u64,
    seq: u32,
    text: &str,
    opts: &SendMessageOptions<'_>,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.write_string(text);
    w.write_u64(now_unix_millis());
    w.write_i32(opts.lon);
    w.write_i32(opts.lat);
    w.write_u8(opts.media_type);
    w.write_u64(opts.object_id); // ObjectID
    w.write_bytes_u16(opts.thumbnail);
    w.write_u8(opts.flags);
    w.write_bytes_u16(opts.large_thumbnail); // LargeThumbnail
    w.write_u32(opts.duration);
    w.write_u32(0); // UploadDuration
    w.write_string(opts.msg_info);
    w.write_string(opts.download_id);
    w.write_string(opts.bucket);
    w.write_u16(opts.chat_type);
    w.write_u32(0); // TimebombInSec
    w.write_u64(opts.ex_flags);
    w.write_u64(0); // ClientMediaType
    w.write_string(""); // MediaTypeExtraData
    w.write_string(opts.replied_mid);
    w.write_string_array_u16(opts.mentioned_mids);
    w.write_string(opts.message_extra_data);
    w.write_u64(0); // ScheduledMessageToken
    w.write_u32(0); // CommentThreadID
    w.into_bytes()
}

pub fn encode_send_group_message(
    udid: &[u8; 20],
    group_id: u64,
    seq: u32,
    text: &str,
    media_type: u8,
    download_id: &str,
    bucket: &str,
) -> Vec<u8> {
    encode_send_group_message_with_options(
        udid,
        group_id,
        seq,
        text,
        &SendMessageOptions {
            media_type,
            download_id,
            bucket,
            ..Default::default()
        },
    )
}

/// `CSendMessageReplyMsg` (opcode 74).
#[derive(Debug, Clone)]
pub struct SendMessageReplyMsg {
    pub udid: [u8; 20],
    pub seq: u32,
    pub message_token: u64,
    pub status: u8,
    pub seq_in_pg: u32,
    pub msg_info: String,
}

impl SendMessageReplyMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        Ok(Self {
            udid: r.read_fixed::<20>()?,
            seq: r.read_u32()?,
            message_token: r.read_u64()?,
            status: r.read_u8_or_default(),
            seq_in_pg: r.read_u32_or_default(),
            msg_info: r.read_string_or_default(),
        })
    }
}

/// `CMessageReceivedMsg` (opcode 75).
#[derive(Debug, Clone)]
pub struct MessageReceivedMsg {
    pub origin_phone_number: String,
    pub to_udid: [u8; 20],
    pub message_token: u64,
    pub text: String,
    pub time_sent: u64,
    pub flags: u32,
    pub message_seq: u32,
    pub media_type: u8,
    pub lon: i32,
    pub lat: i32,
    pub bucket_name: String,
    pub download_id: String,
    pub thumbnail: Vec<u8>,
    pub client_name: String,
    pub server_time: u64,
    pub duration: u32,
    pub msg_info: String,
    pub peer_emid: String,
}

impl MessageReceivedMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let origin_phone_number = r.read_string()?;
        let to_udid = r.read_fixed::<20>()?;
        let message_token = r.read_u64()?;
        let text = r.read_string_or_default();
        let time_sent = r.read_u64_or_default();
        let flags = r.read_u32_or_default();
        let message_seq = r.read_u32_or_default();
        let lon = r.read_i32_or_default();
        let lat = r.read_i32_or_default();
        let media_type = r.read_u8_or_default();
        let bucket_name = r.read_string_or_default();
        let download_id = r.read_string_or_default();
        let thumbnail = r.read_bytes_u16_or_default();
        let client_name = r.read_string_or_default();
        let server_time = r.read_u64_or_default();
        let duration = r.read_u32_or_default();
        let _upload_dur = r.read_u32_or_default();
        let msg_info = r.read_string_or_default();
        let _chat_type = r.read_u16_or_default();
        let _timebomb = r.read_u32_or_default();
        let _to_vln = r.read_string_or_default();
        let peer_emid = r.read_string_or_default();
        Ok(Self {
            origin_phone_number,
            to_udid,
            message_token,
            text,
            time_sent: normalize_viber_ts_ms(time_sent),
            flags,
            message_seq,
            media_type,
            lon,
            lat,
            bucket_name,
            download_id,
            thumbnail,
            client_name,
            server_time: normalize_viber_ts_ms(server_time),
            duration,
            msg_info,
            peer_emid,
        })
    }
}

/// `CGroupMessageReceivedMsg` (opcode 101).
#[derive(Debug, Clone)]
pub struct GroupMessageReceivedMsg {
    pub to_udid: [u8; 20],
    pub group_id: u64,
    pub group_name: String,
    pub message_token: u64,
    pub origin_phone_number: String,
    pub text: String,
    pub time_sent: u64,
    pub flags: u32,
    pub message_seq: u32,
    pub client_name: String,
    pub server_time: u64,
    pub lon: i32,
    pub lat: i32,
    pub media_type: u8,
    pub bucket_name: String,
    pub download_id: String,
    pub thumbnail: Vec<u8>,
    pub duration: u32,
    pub msg_info: String,
}

impl GroupMessageReceivedMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let to_udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let group_name = r.read_string_or_default();
        let message_token = r.read_u64()?;
        let origin_phone_number = r.read_string_or_default();
        let text = r.read_string_or_default();
        let time_sent = r.read_u64_or_default();
        let flags = r.read_u32_or_default();
        let message_seq = r.read_u32_or_default();
        let client_name = r.read_string_or_default();
        let server_time = r.read_u64_or_default();
        let lon = r.read_i32_or_default();
        let lat = r.read_i32_or_default();
        let media_type = r.read_u8_or_default();
        let bucket_name = r.read_string_or_default();
        let download_id = r.read_string_or_default();
        let small_thumb = r.read_bytes_u16_or_default();
        let large_thumb = r.read_bytes_u16_or_default();
        let thumbnail = if !large_thumb.is_empty() {
            large_thumb
        } else {
            small_thumb
        };
        let duration = r.read_u32_or_default();
        let _upload_dur = r.read_u32_or_default();
        let msg_info = r.read_string_or_default();
        Ok(Self {
            to_udid,
            group_id,
            group_name,
            message_token,
            origin_phone_number,
            text,
            time_sent: normalize_viber_ts_ms(time_sent),
            flags,
            message_seq,
            client_name,
            server_time: normalize_viber_ts_ms(server_time),
            lon,
            lat,
            media_type,
            bucket_name,
            download_id,
            thumbnail,
            duration,
            msg_info,
        })
    }
}

/// `CMessageReceivedAckMsg` (opcode 76, `0x141134e50` + `0x141131800`).
pub fn encode_message_received_ack(token: u64) -> Vec<u8> {
    encode_message_received_ack_with_detail(token, 0, "")
}

/// `CMessageReceivedAckMsg` (opcode 76) with explicit `decryption_status` (`0 = OK`, `6 = MISSING_KEY`).
pub fn encode_message_received_ack_with_status(token: u64, decryption_status: u16) -> Vec<u8> {
    encode_message_received_ack_with_detail(token, decryption_status, "")
}

/// Full `CMessageReceivedAckMsg` (opcode 76, `0x141134e50` -> `0x141131800`):
/// `token(u64) + flags(u16) + decryption_status(u16) + client_status(u16) + str1 + str2 + err_detail`.
pub fn encode_message_received_ack_with_detail(
    token: u64,
    decryption_status: u16,
    err_detail: &str,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(token);
    w.write_u16(0); // flags
    w.write_u16(decryption_status);
    w.write_u16(0); // client_status
    w.write_string("");
    w.write_string("");
    w.write_string(err_detail);
    w.into_bytes()
}

/// `CEnd2EndRecvSecureMsg` (opcode 306 / `0x132`, verified 1:1 against `0x141364480..0x1413491b0`
/// and `0x14111a450`).
#[derive(Debug, Clone)]
pub struct End2EndRecvSecureMsg {
    pub to_udid: [u8; 20],
    pub message_token: u64,
    pub message_seq: u32,
    pub origin_phone_number: String,
    pub sender_cid: u32,
    pub flags: u32,
    pub media_type: u8,
    pub download_id: String,
    pub bucket_name: String,
    pub client_name: String,
    pub server_time: u64,
    pub ratchet: [u8; 56],
    pub encrypted_data: Vec<u8>,
    pub data_tag: [u8; 16],
    pub encrypted_thumb: Vec<u8>,
    pub thumb_tag: [u8; 16],
    pub chat_type: u16,
    pub timebomb: u32,
    pub peer_emid: String,
    pub extra_str: String,
}

impl End2EndRecvSecureMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        // `sub_141364480`
        let to_udid = r.read_fixed::<20>()?;
        let message_token = r.read_u64()?;
        let message_seq = r.read_u32()?;
        let origin_phone_number = r.read_string()?;
        let sender_cid = r.read_u32()?;
        let flags = r.read_u32()?;
        let media_type = r.read_u8()?;
        // `sub_1413608B0`: note wire order in 306 is download_id (`+88` -> `v55`),
        // bucket_name (`+120` -> `v54`), client_name (`+152` -> `v59`).
        let download_id = r.read_string()?;
        let bucket_name = r.read_string()?;
        let client_name = r.read_string()?;
        let server_time_secs = r.read_u64()?;
        let ratchet = r.read_fixed::<56>()?;
        let encrypted_data = r.read_bytes_u16_or_default();
        let data_tag = r.read_fixed::<16>()?;
        // `sub_14135D810`
        let encrypted_thumb = r.read_bytes_u16_or_default();
        let thumb_tag = r.read_fixed::<16>().unwrap_or([0u8; 16]);
        let chat_type = r.read_u16_or_default();
        // `sub_141359240`
        let timebomb = r.read_u32_or_default();
        let peer_emid = r.read_string_or_default();
        // `sub_1413491B0`
        let extra_str = r.read_string_or_default();
        Ok(Self {
            to_udid,
            message_token,
            message_seq,
            origin_phone_number,
            sender_cid,
            flags,
            media_type,
            download_id,
            bucket_name,
            client_name,
            server_time: normalize_viber_ts_ms(server_time_secs),
            ratchet,
            encrypted_data,
            data_tag,
            encrypted_thumb,
            thumb_tag,
            chat_type,
            timebomb,
            peer_emid,
            extra_str,
        })
    }
}

/// `CEnd2EndRecvSecureGroupMsg` (opcode 312 / `0x138`, verified 1:1 against `0x1413645f0..0x141353810`).
#[derive(Debug, Clone)]
pub struct End2EndRecvSecureGroupMsg {
    pub sender_cid: u32,
    pub sender_mid: String,
    pub flags: u32,
    pub message_token: u64,
    pub group_id: u64,
    pub server_time: u64,
    pub media_type: u8,
    pub bucket_name: String,
    pub download_id: String,
    pub client_name: String,
    pub time_sent: u64,
    pub message_seq: u32,
    pub nonce_lo: u32,
    pub group_ratchet_counter: u32,
    pub encrypted_data: Vec<u8>,
    pub data_tag: [u8; 16],
    pub encrypted_thumb: Vec<u8>,
    pub thumb_tag: [u8; 16],
}

impl End2EndRecvSecureGroupMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let sender_cid = r.read_u32()?;
        let sender_mid = r.read_string_or_default();
        let flags = r.read_u32_or_default();
        let message_token = r.read_u64()?;
        let group_id = r.read_u64()?;
        let server_time = r.read_u64_or_default();
        let media_type = r.read_u8_or_default();
        let bucket_name = r.read_string_or_default();
        let download_id = r.read_string_or_default();
        let client_name = r.read_string_or_default();
        let time_sent = r.read_u64_or_default();
        let message_seq = r.read_u32_or_default();
        let nonce_lo = r.read_u32_or_default();
        let group_ratchet_counter = r.read_u32_or_default();
        let enc_len = r.read_u32_or_default() as usize;
        let encrypted_data = r.read_exact(enc_len.min(r.remaining()))?.to_vec();
        let data_tag = r.read_fixed::<16>().unwrap_or([0u8; 16]);
        let encrypted_thumb = r.read_bytes_u16_or_default();
        let thumb_tag = r.read_fixed::<16>().unwrap_or([0u8; 16]);
        Ok(Self {
            sender_cid,
            sender_mid,
            flags,
            message_token,
            group_id,
            server_time: normalize_viber_ts_ms(server_time),
            media_type,
            bucket_name,
            download_id,
            client_name,
            time_sent: normalize_viber_ts_ms(time_sent),
            message_seq,
            nonce_lo,
            group_ratchet_counter,
            encrypted_data,
            data_tag,
            encrypted_thumb,
            thumb_tag,
        })
    }
}

/// Decrypted inner payload of `CEnd2EndRecvSecureMsg (306)` and `CEnd2EndRecvSecureGroupMsg (312)`
/// (`0x1410f03a0` + trailing `0x1410f8bd0` media encryption params).
#[derive(Debug, Clone, Default)]
pub struct SecureGroupInnerPlaintext {
    pub text: String,
    pub time_sent_ms: u64,
    pub lon: i32,
    pub lat: i32,
    pub duration: u32,
    pub upload_duration: u32,
    pub msg_info: String,
    pub enc_key: [u8; 16],
    pub enc_tag: [u8; 16],
    pub enc_flags: u16,
}

impl SecureGroupInnerPlaintext {
    pub fn decode(pt: &[u8]) -> Self {
        let mut r = Reader::new(pt);
        let text = r.read_string_or_default();
        let time_sent_secs = r.read_u64_or_default();
        let lon = r.read_i32_or_default();
        let lat = r.read_i32_or_default();
        let duration = r.read_u32_or_default();
        let upload_duration = r.read_u32_or_default();
        let msg_info = r.read_string_or_default();
        // `sub_1410F8BD0`: optional 16B key + 16B tag + optional u16 flags
        let (enc_key, enc_tag, enc_flags) = if r.remaining() >= 32 {
            let k = r.read_fixed::<16>().unwrap_or([0u8; 16]);
            let t = r.read_fixed::<16>().unwrap_or([0u8; 16]);
            let f = r.read_u16_or_default();
            (k, t, f)
        } else {
            ([0u8; 16], [0u8; 16], 0)
        };
        Self {
            text,
            time_sent_ms: normalize_viber_ts_ms(time_sent_secs),
            lon,
            lat,
            duration,
            upload_duration,
            msg_info,
            enc_key,
            enc_tag,
            enc_flags,
        }
    }

    /// Returns 34-byte hex (`key[16] || tag[16] || flags[u16_le]`) if a non-zero media key is present.
    pub fn enc_params_hex(&self) -> String {
        if self.enc_key.iter().all(|&b| b == 0) {
            return String::new();
        }
        let mut buf = Vec::with_capacity(34);
        buf.extend_from_slice(&self.enc_key);
        buf.extend_from_slice(&self.enc_tag);
        buf.extend_from_slice(&self.enc_flags.to_le_bytes());
        hex::encode(buf)
    }
}

/// `CGroupMessageLike` (opcode 337 / `0x151`).
#[derive(Debug, Clone)]
pub struct GroupMessageLikeMsg {
    pub message_token: u64,
    pub like_token: u64,
    pub group_id: u64,
    pub sender_mid: String,
    pub action: u32,
    pub emoji: String,
}

impl GroupMessageLikeMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let message_token = r.read_u64_or_default();
        let like_token = r.read_u64_or_default();
        let group_id = r.read_u64_or_default();
        let sender_mid = r.read_string_or_default();
        let action = r.read_u32_or_default();
        let _time = r.read_u64_or_default();
        let emoji = r.read_string_or_default();
        Ok(Self {
            message_token,
            like_token,
            group_id,
            sender_mid,
            action,
            emoji,
        })
    }
}

/// `CGroupMessageLikeAck` (opcode 338 / `0x152`).
pub fn encode_group_message_like_ack(like_token: u64) -> Vec<u8> {
    like_token.to_le_bytes().to_vec()
}

/// `CMessageDeliveredMsg` (opcode 85).
#[derive(Debug, Clone)]
pub struct MessageDeliveredMsg {
    pub from_udid: [u8; 20],
    pub message_token: u64,
    pub time_delivered: u64,
    pub message_seq: u32,
    pub flags: u32,
    pub from_number: String,
}

impl MessageDeliveredMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        Ok(Self {
            from_udid: r.read_fixed::<20>()?,
            message_token: r.read_u64()?,
            time_delivered: r.read_u64_or_default(),
            message_seq: r.read_u32_or_default(),
            flags: r.read_u32_or_default(),
            from_number: r.read_string_or_default(),
        })
    }
}

/// `CMessageDeliveredAckMsg` (opcode 86).
pub fn encode_message_delivered_ack(token: u64) -> Vec<u8> {
    token.to_le_bytes().to_vec()
}

/// `CUserIsTypingMsg` (opcode 42, outgoing 1:1).
pub fn encode_user_is_typing(udid: &[u8; 20], to_number: &str, active: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string(to_number);
    w.write_i8(if active { 1 } else { 0 });
    w.write_u16(0); // ChatType
    w.write_u8(0); // ActivityType
    w.into_bytes()
}

/// `CGroupUserIsTypingMsg` (opcode 103, outgoing group).
pub fn encode_group_user_is_typing(group_id: u64, udid: &[u8; 20], active: bool) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(group_id);
    w.write_raw(udid);
    w.write_i8(if active { 1 } else { 0 });
    w.write_u8(0); // ActivityType
    w.into_bytes()
}

// =========================================================================
// Groups, Contacts, Users & Sync (104/105, 184/185, 410/171, 412/413, 449/450)
// =========================================================================

pub fn encode_recover_groups(udid: &[u8; 20]) -> Vec<u8> {
    udid.to_vec()
}

pub fn encode_recover_group_chats(udid: &[u8; 20]) -> Vec<u8> {
    udid.to_vec()
}

pub fn encode_recover_public_accounts(udid: &[u8; 20]) -> Vec<u8> {
    udid.to_vec()
}

pub fn encode_get_group_info(udid: &[u8; 20], group_id: u64, seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.into_bytes()
}

pub fn encode_get_users_details_v2(
    udid: &[u8; 20],
    user_ids: &[String],
    input_type: u8,
    seq: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string_array_u16(user_ids);
    w.write_u8(input_type);
    w.write_u32(seq);
    w.into_bytes()
}

pub fn encode_address_book_for_secondary_ack(
    udid: &[u8; 20],
    gen_num: u16,
    last_msg: i8,
    seq: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u16(gen_num);
    w.write_i8(last_msg);
    w.write_u32(seq);
    w.into_bytes()
}

pub fn encode_get_personal_details(seq: u32) -> Vec<u8> {
    seq.to_le_bytes().to_vec()
}

/// `CGroupSynchedMsg` (opcode 138, `struct 0x1458c3f04`).
#[derive(Debug, Clone)]
pub struct GroupSynchedMsg {
    pub udid: [u8; 20],
    pub group_id: u64,
    pub flags: u32,
    pub last_message_token: u64,
    pub seq_in_pg: u32,
    pub time_sent: u64,
    pub is_dm: i8,
}

impl GroupSynchedMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        Ok(Self {
            udid: r.read_fixed::<20>()?,
            group_id: r.read_u64()?,
            flags: r.read_u32_or_default(),
            last_message_token: r.read_u64_or_default(),
            seq_in_pg: r.read_u32_or_default(),
            time_sent: r.read_u64_or_default(),
            is_dm: r.read_i8_or_default(),
        })
    }
}

/// `CGetPublicGroupInfoReplyMsg` (opcode 227, `sub_1411C83A0` -> `sub_1412BA090`).
#[derive(Debug, Clone)]
pub struct PublicGroupInfoReplyMsg {
    pub group_id: u64,
    pub group_type: u8,
    pub seq: u32,
    pub group_name: String,
    pub icon_download_id: String,
    pub watchers_count: u32,
}

impl PublicGroupInfoReplyMsg {
    /// Decodes `CGetPublicGroupInfoReplyMsg` (opcode 227, `sub_1411C83A0` -> `sub_1412BA090` +
    /// `PublicGroupUserInfo` `sub_1412B8E60`).
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let group_type = r.read_u8_or_default();
        // Members: ArrayU16<PublicGroupUserInfo>
        let mcount = r.read_u16_or_default() as usize;
        for _ in 0..mcount.min(4096) {
            if r.is_eof() {
                break;
            }
            let _phone = r.read_string_or_default();
            let _enc_phone = r.read_string_or_default();
            let _name = r.read_string_or_default();
            let _dlid = r.read_string_or_default();
            let _role = r.read_u8_or_default();
        }
        let _group_role = r.read_u8_or_default();
        let watchers_count = r.read_u32_or_default();
        let _message_id = r.read_u32_or_default();
        let _status = r.read_u8_or_default();
        let seq = r.read_u32_or_default();
        let _flags = r.read_u8_or_default();
        // GroupAttributes: GroupName, GroupUri, IconDownloadID, ...
        let group_name = r.read_string_or_default();
        let _uri = r.read_string_or_default();
        let icon_download_id = r.read_string_or_default();
        Ok(Self {
            group_id,
            group_type,
            seq,
            group_name,
            icon_download_id,
            watchers_count,
        })
    }
}

/// `CGetPublicGroupInfoMsg` (opcode 226, `sub_1411C8060`): `UDID(20B) + GroupID(u64) + Seq(u32)`.
pub fn encode_get_public_group_info(udid: &[u8; 20], group_id: u64, seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.into_bytes()
}

/// `CShareSecureMessagePrekeysMsg` (opcode 301 / `0x12d`, `sub_14131BE60` -> `sub_14116BA50`):
/// `token(u64) + count(u32) + count * (pub_key1[32] || pub_key2[32])`.
pub fn encode_share_prekeys(token: u64, prekeys: &[[u8; 64]]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(token);
    w.write_u32(prekeys.len() as u32);
    for pk in prekeys {
        w.write_raw(pk);
    }
    w.into_bytes()
}

/// `CEnd2EndInitiateSecondarySyncMsg` (opcode 350 / `0x15e`, `sub_14112D6A0`): `Seq(u32)`.
pub fn encode_initiate_secondary_sync(seq: u32) -> Vec<u8> {
    seq.to_le_bytes().to_vec()
}

/// `CSyncDataToMyDevicesMsg` (opcode 483 / `0x1e3`, `sub_1402500B0` -> `sub_1410E5CE1` ->
/// `sub_1410F4DB0` -> `sub_1410FA950` + `sub_1410F5BD0`).
///
/// Triggers the "Sync chat history?" prompt on the primary phone when called with
/// `{"Type":"SyncHistory","Action":"Handshake","SecondaryID":"<udid_hex>"}`,
/// `op_code = 0`, `sync_flags = 1`.
pub fn encode_sync_data_to_my_devices(
    udid: &[u8; 20],
    payload: &[u8],
    op_code: u16,
    sync_flags: u64,
    seq: u32,
    object_id: u64,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    // EncryptedData: ArrayU32<u8>
    w.write_u32(payload.len() as u32);
    w.write_raw(payload);
    // DataTag: Bytes16
    w.write_raw(&[0u8; 16]);
    // RatchetMap: count = 0
    w.write_u16(0);
    w.write_u16(op_code);
    w.write_u64(sync_flags);
    w.write_u32(seq);
    w.write_u64(object_id);
    w.into_bytes()
}

/// Builds the exact `RestoreHistoryManager::restoreFromPrimary` JSON handshake payload
/// (`sub_1404FEB9C` -> `sub_1404FCE50`, `sync_flags = 1 | 4` for plaintext when no E2EE ratchet exists, `0x1410c84c9`).
pub fn sync_history_handshake_json(udid: &[u8; 20]) -> String {
    let udid_hex = hex::encode(udid);
    format!(r#"{{"Action":"Handshake","SecondaryID":"{udid_hex}","Type":"SyncHistory"}}"#)
}

/// Builds the exact `RestoreHistoryManager::cancel` JSON payload (`0x1404fc770`).
pub fn sync_history_canceled_json(udid: &[u8; 20]) -> String {
    let udid_hex = hex::encode(udid);
    format!(r#"{{"Action":"Canceled","SecondaryID":"{udid_hex}","Type":"SyncHistory"}}"#)
}

/// Builds the exact `RestoreHistoryManager::onMobileHandshake` JSON `Request` payload (`0x1404fc4d0`):
/// sent immediately after the phone echoes back `Action: "Handshake"`, triggering the approval prompt on phone.
pub fn sync_history_request_json(udid: &[u8; 20], from_token: Option<u64>) -> String {
    let udid_hex = hex::encode(udid);
    if let Some(tok) = from_token.filter(|&t| t == 1 || (t >> 32) != 0) {
        format!(
            r#"{{"Action":"Request","FromToken":"{tok}","MyNotes":true,"SecondaryID":"{udid_hex}","Type":"SyncHistory"}}"#
        )
    } else {
        format!(
            r#"{{"Action":"Request","MyNotes":true,"SecondaryID":"{udid_hex}","Type":"SyncHistory"}}"#
        )
    }
}

pub fn encode_sync_history_handshake(udid: &[u8; 20], seq: u32) -> Vec<u8> {
    let json = sync_history_handshake_json(udid);
    encode_sync_data_to_my_devices(udid, json.as_bytes(), 0, 1 | 4, seq, 0)
}

/// Encrypted `CSyncDataToMyDevicesMsg` (opcode 483, `0x1410c84f7` -> `0x1410f4db0`):
/// `SyncFlags = 1` (bit 2 cleared), `DataTag(16B)`, `RatchetMap: ArrayU16<(cid: u32, ratchet: 56B)>`.
pub fn encode_sync_data_to_my_devices_encrypted(
    udid: &[u8; 20],
    encrypted_payload: &[u8],
    data_tag: &[u8; 16],
    ratchet_map: &[(u32, [u8; 56])],
    op_code: u16,
    sync_flags: u64,
    seq: u32,
    object_id: u64,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u32(encrypted_payload.len() as u32);
    w.write_raw(encrypted_payload);
    w.write_raw(data_tag);
    w.write_u16(ratchet_map.len() as u16);
    for (cid, ratchet) in ratchet_map {
        w.write_u32(*cid);
        w.write_raw(ratchet);
    }
    w.write_u16(op_code);
    w.write_u64(sync_flags & !4);
    w.write_u32(seq);
    w.write_u64(object_id);
    w.into_bytes()
}

/// Decoded `CSyncDataFromMyOtherDeviceMsg` (opcode 485).
#[derive(Debug, Clone)]
pub struct SyncDataFromMyOtherDeviceMsg {
    pub udid: [u8; 20],
    pub encrypted_data: Vec<u8>,
    pub data_tag: [u8; 16],
    pub ratchet: [u8; 56],
    pub from_cid: u32,
    pub op_code: u16,
    pub token: u64,
    pub sync_flags: u64,
    pub download_id: String,
}

impl SyncDataFromMyOtherDeviceMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let udid = r.read_fixed::<20>()?;
        let enc_len = r.read_u32_or_default() as usize;
        let encrypted_data = r
            .read_exact(enc_len.min(r.remaining()))
            .unwrap_or(&[])
            .to_vec();
        let data_tag = r.read_fixed::<16>().unwrap_or([0u8; 16]);
        let ratchet = r.read_fixed::<56>().unwrap_or([0u8; 56]);
        let from_cid = r.read_u32_or_default();
        let op_code = r.read_u16_or_default();
        let token = r.read_u64_or_default();
        let sync_flags = r.read_u64_or_default();
        let download_id = r.read_string_or_default();
        Ok(Self {
            udid,
            encrypted_data,
            data_tag,
            ratchet,
            from_cid,
            op_code,
            token,
            sync_flags,
            download_id,
        })
    }
}

/// `CSyncDataFromMyOtherDeviceAckMsg` (opcode 486, `struct 0x1458cb1f4`: `UDID(20B) + Token(u64)`).
pub fn encode_sync_data_from_other_device_ack(udid: &[u8; 20], token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(token);
    w.into_bytes()
}

/// `CEnd2EndRecvStartSessionMsg` (opcode 305 / `0x131`, `0x1413536d0` -> `0x14135bbb0`).
#[derive(Debug, Clone)]
pub struct End2EndRecvStartSessionMsg {
    pub token: u64,
    pub sender_mid: String,
    pub sender_cid: u32,
    pub sender_identity_pub: [u8; 32],
    pub our_prekey_pub1: [u8; 32],
    pub sender_eph1: [u8; 32],
    pub sender_eph2: [u8; 32],
}

impl End2EndRecvStartSessionMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let token = r.read_u64()?;
        let sender_mid = r.read_string()?;
        let sender_cid = r.read_u32()?;
        let sender_identity_pub = r.read_fixed::<32>()?;
        let our_prekey_pub1 = r.read_fixed::<32>()?;
        let sender_eph1 = r.read_fixed::<32>()?;
        let sender_eph2 = r.read_fixed::<32>()?;
        Ok(Self {
            token,
            sender_mid,
            sender_cid,
            sender_identity_pub,
            our_prekey_pub1,
            sender_eph1,
            sender_eph2,
        })
    }
}

/// `CEnd2EndRecvStartSessionAckMsg` (opcode 324 / `0x144`, `0x14112d444`): `token(u64) + status(u32)`.
pub fn encode_end2end_start_session_ack(token: u64, status: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(token);
    w.write_u32(status);
    w.into_bytes()
}

/// Full `CGroupChangedMsg` (opcode 114, binary deserializer `0x1413655b0..0x141367990`),
/// including `CGroupSecurityAttributes` (`0x1413670f0`) and `FromCID` (`0x141366720`).
#[derive(Debug, Clone)]
pub struct GroupChangedMsg {
    pub group_id: u64,
    pub message_token: u64,
    pub time_changed: u64,
    pub flags: u32,
    pub origin_phone_number: String,
    pub client_name: String,
    pub group_name: String,
    pub group_old_name: String,
    pub members: Vec<(String, String, String, u32)>,
    pub seq_in_pg: u32,
    pub group_type_flags: u32,
    pub group_ratchet_count: u32,
    pub ratchet: [u8; 56],
    pub encrypted_secret: Vec<u8>,
    pub message_tag: [u8; 16],
    pub from_cid: u32,
}

impl GroupChangedMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let message_token = r.read_u64()?;
        let time_changed = r.read_u64_or_default();
        let flags = r.read_u32_or_default();
        let origin_phone_number = r.read_string_or_default();
        let _message_type = r.read_u32_or_default(); // 0x141367868 (+0x58)
        let client_name = r.read_string_or_default();
        let group_name = r.read_string_or_default();
        let group_old_name = if !r.is_eof() {
            r.read_string_or_default()
        } else {
            String::new()
        };
        // CGroupAttributesChanged (0x141362ff0 at +0xc0):
        // 5 strings + Tags(u16 count * String) + Location(8B) + Country(String) + Revision(u32) + Flags(u32) + u16
        if !r.is_eof() {
            let _attr_name = r.read_string_or_default();
            let _attr_uri = r.read_string_or_default();
            let _attr_icon = r.read_string_or_default();
            let _attr_bg = r.read_string_or_default();
            let _attr_tagline = r.read_string_or_default();
            let tag_count = r.read_u16_or_default() as usize;
            for _ in 0..tag_count.min(256) {
                if r.is_eof() {
                    break;
                }
                let _ = r.read_string_or_default();
            }
            let _loc_lon = r.read_i32_or_default();
            let _loc_lat = r.read_i32_or_default();
            let _country = r.read_string_or_default();
            let _rev = r.read_u32_or_default();
            let _aflags = r.read_u32_or_default();
            let _agtype = r.read_u16_or_default();
        }
        // Members (0x14021ca70 at +0x1b0): u16 count * (String, String, String, u32)
        let mut members = Vec::new();
        if !r.is_eof() {
            let mcount = r.read_u16_or_default() as usize;
            for _ in 0..mcount.min(4096) {
                if r.is_eof() {
                    break;
                }
                let s1 = r.read_string_or_default();
                let s2 = r.read_string_or_default();
                let s3 = r.read_string_or_default();
                let role = r.read_u32_or_default();
                members.push((s1, s2, s3, role));
            }
        }
        let seq_in_pg = if !r.is_eof() { r.read_u32_or_default() } else { 0 };
        let _group_type = if !r.is_eof() { r.read_u8_or_default() } else { 0 }; // 0x141367369 (+0x1cc)
        let group_type_flags = if !r.is_eof() { r.read_u32_or_default() } else { 0 }; // 0x141366f23 (+0x1d0)
        // CGroupSecurityAttributes (0x1413670f0 at +0x1d8) + FromCID (0x141366791 at +0x240)
        let mut group_ratchet_count = 0u32;
        let mut ratchet = [0u8; 56];
        let mut encrypted_secret = Vec::new();
        let mut message_tag = [0u8; 16];
        let mut from_cid = 0u32;
        if r.remaining() >= 4 + 56 + 4 + 16 {
            group_ratchet_count = r.read_u32_or_default();
            if let Ok(rt) = r.read_fixed::<56>() {
                ratchet = rt;
            }
            let sec_len = r.read_u32_or_default() as usize;
            if sec_len > 0 && sec_len <= 0x100000 && sec_len <= r.remaining() {
                if let Ok(raw) = r.read_exact(sec_len) {
                    encrypted_secret = raw.to_vec();
                }
            }
            if let Ok(tag) = r.read_fixed::<16>() {
                message_tag = tag;
            }
            if !r.is_eof() {
                from_cid = r.read_u32_or_default();
            }
        }
        Ok(Self {
            group_id,
            message_token,
            time_changed,
            flags,
            origin_phone_number,
            client_name,
            group_name,
            group_old_name,
            members,
            seq_in_pg,
            group_type_flags,
            group_ratchet_count,
            ratchet,
            encrypted_secret,
            message_tag,
            from_cid,
        })
    }
}

/// Leading header of `CGroupChangedMsg` (opcode 114, `0x141316c00`):
/// `ToUDID(20B) + GroupID(u64) + MessageToken(u64) + TimeChanged(u64) + Flags(u32)`.
#[derive(Debug, Clone)]
pub struct GroupChangedHeader {
    pub group_id: u64,
    pub message_token: u64,
    pub time_changed: u64,
    pub flags: u32,
}

impl GroupChangedHeader {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let message_token = r.read_u64()?;
        let time_changed = r.read_u64_or_default();
        let flags = r.read_u32_or_default();
        Ok(Self {
            group_id,
            message_token,
            time_changed,
            flags,
        })
    }
}

/// `CGroupChangedAckMsg` (opcode 115, `0x1411dffb0`): `GroupID(u64) + MessageToken(u64) + Flags(u16)`.
pub fn encode_group_changed_ack(group_id: u64, message_token: u64, flags: u16) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(group_id);
    w.write_u64(message_token);
    w.write_u16(flags);
    w.into_bytes()
}

pub fn encode_sync_conversation(
    udid: &[u8; 20],
    peer_number: &str,
    last_message_token: u64,
    flags: u32,
    seq: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string(peer_number);
    w.write_u64(last_message_token);
    w.write_u32(flags);
    w.write_u16(0); // ChatType
    w.write_i8(0); // IsDM
    w.write_u32(0); // DmState
    w.write_u32(seq);
    w.into_bytes()
}

pub fn encode_sync_group(
    udid: &[u8; 20],
    group_id: u64,
    flags: u32,
    last_message_token: u64,
    seq: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(flags);
    w.write_u64(last_message_token);
    w.write_u32(0); // SeqInPG
    w.write_u16(0); // Senders count
    w.write_i8(0); // IsDM
    w.write_u32(0); // DmState
    w.write_u32(seq);
    w.into_bytes()
}

#[derive(Debug, Clone)]
pub struct GroupMemberInfo {
    pub phone_number: String,
    pub client_name: String,
    pub download_id: String,
    pub role: u32,
}

#[derive(Debug, Clone)]
pub struct GroupInfoReplyMsg {
    pub group_id: u64,
    pub group_name: String,
    pub icon_download_id: String,
    pub members: Vec<GroupMemberInfo>,
    pub status: u8,
    pub seq: u32,
}

impl GroupInfoReplyMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let mut group_name = r.read_string_or_default();

        // Members: ArrayU16<MemberStruct(PhoneNumber, ClientName, DownloadID)>
        let mut members = Vec::new();
        let mem_count = r.read_u16_or_default() as usize;
        for _ in 0..mem_count {
            if r.is_eof() {
                break;
            }
            let phone = r.read_string_or_default();
            let name = r.read_string_or_default();
            let dlid = r.read_string_or_default();
            members.push(GroupMemberInfo {
                phone_number: phone,
                client_name: name,
                download_id: dlid,
                role: 0,
            });
        }
        let status = r.read_u8_or_default();
        let _flags = r.read_u8_or_default();
        let seq = r.read_u32_or_default();

        // GroupAttributes (11 fields)
        let mut icon_download_id = String::new();
        if !r.is_eof() {
            let attr_name = r.read_string_or_default();
            if group_name.is_empty() && !attr_name.is_empty() {
                group_name = attr_name;
            }
            let _attr_uri = r.read_string_or_default();
            icon_download_id = r.read_string_or_default();
            let _bg = r.read_string_or_default();
            let _tagline = r.read_string_or_default();
            let tag_count = r.read_u16_or_default() as usize;
            for _ in 0..tag_count {
                let _ = r.read_string_or_default();
            }
            let _lon = r.read_i32_or_default();
            let _lat = r.read_i32_or_default();
            let _country = r.read_string_or_default();
            let _gtype = r.read_u32_or_default();
            let _rev = r.read_u32_or_default();
            let _aflags = r.read_u16_or_default();
        }

        // MembersWithRole
        if !r.is_eof() {
            let mwr_count = r.read_u16_or_default() as usize;
            if mwr_count > 0 && mwr_count < 4096 {
                let mut rich = Vec::with_capacity(mwr_count);
                for _ in 0..mwr_count {
                    if r.is_eof() {
                        break;
                    }
                    let phone = r.read_string_or_default();
                    let name = r.read_string_or_default();
                    let dlid = r.read_string_or_default();
                    let role = r.read_u32_or_default();
                    rich.push(GroupMemberInfo {
                        phone_number: phone,
                        client_name: name,
                        download_id: dlid,
                        role,
                    });
                }
                if !rich.is_empty() {
                    members = rich;
                }
            }
        }

        Ok(Self {
            group_id,
            group_name,
            icon_download_id,
            members,
            status,
            seq,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RecoveredGroup {
    pub group_id: u64,
    pub group_name: String,
    pub icon_download_id: String,
    pub members: Vec<String>,
    pub flags: u8,
}

#[derive(Debug, Clone)]
pub struct RecoverGroupsReplyMsg {
    pub groups: Vec<RecoveredGroup>,
    pub users: Vec<GroupMemberInfo>,
    pub status: u8,
    pub seq: u32,
    pub last: bool,
}

impl RecoverGroupsReplyMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let mut groups = Vec::new();
        let gcount = r.read_u16_or_default() as usize;
        for _ in 0..gcount.min(2048) {
            if r.is_eof() {
                break;
            }
            let group_id = r.read_u64_or_default();
            let group_name = r.read_string_or_default();
            let mcount = r.read_u16_or_default() as usize;
            let mut members = Vec::with_capacity(mcount.min(1024));
            for _ in 0..mcount.min(1024) {
                members.push(r.read_string_or_default());
            }
            let flags = r.read_u8_or_default();
            groups.push(RecoveredGroup {
                group_id,
                group_name,
                icon_download_id: String::new(),
                members,
                flags,
            });
        }
        // Users map/array: best-effort parse
        let mut users = Vec::new();
        let ucount = r.read_u16_or_default() as usize;
        for _ in 0..ucount.min(4096) {
            if r.is_eof() {
                break;
            }
            let phone = r.read_string_or_default();
            let name = r.read_string_or_default();
            let dlid = r.read_string_or_default();
            if !phone.is_empty() || !name.is_empty() {
                users.push(GroupMemberInfo {
                    phone_number: phone,
                    client_name: name,
                    download_id: dlid,
                    role: 0,
                });
            }
        }
        let status = r.read_u8_or_default();
        let seq = r.read_u32_or_default();
        Ok(Self {
            groups,
            users,
            status,
            seq,
            last: true,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RecoveredGroupChatMember {
    pub mid: String,
    pub role: u8,
}

#[derive(Debug, Clone)]
pub struct RecoveredGroupChat {
    pub group_id: u64,
    pub group_name: String,
    pub icon_download_id: String,
    pub members: Vec<RecoveredGroupChatMember>,
    pub flags: u8,
    pub group_role: u8,
    pub is_secure: bool,
}

#[derive(Debug, Clone)]
pub struct RecoverGroupChatsReplyMsg {
    pub status: u8,
    pub seq: u32,
    pub chunk_seq: u8,
    pub last: bool,
    pub users: Vec<(String, GroupMemberInfo)>,
    pub groups: Vec<RecoveredGroupChat>,
}

impl RecoverGroupChatsReplyMsg {
    /// Decodes `CRecoverGroupChatsReplyMsg` (opcode 450, `struct 0x1458c4134`).
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let status = r.read_u8_or_default();
        let seq = r.read_u32_or_default();
        let chunk_seq = r.read_u8_or_default();
        let last = r.read_i8_or_default() != 0;

        // Users: Map<MID: String, ChatUserInfo (`sub_141362D90` / `sub_1411E24A0`)>
        // ChatUserInfo = MID, VID, PhoneNumber, ClientName, DownloadID, EncryptedPhoneNumber,
        //                GroupRole(u8), ExtraMap(u16 + (String, String)*)
        let mut users = Vec::new();
        let ucount = r.read_u16_or_default() as usize;
        for _ in 0..ucount.min(4096) {
            if r.is_eof() {
                break;
            }
            let key_mid = r.read_string_or_default();
            let val_mid = r.read_string_or_default();
            let _vid = r.read_string_or_default();
            let phone = r.read_string_or_default();
            let name = r.read_string_or_default();
            let dlid = r.read_string_or_default();
            let _enc_phone = r.read_string_or_default();
            let role = r.read_u8_or_default() as u32;
            let extra_cnt = r.read_u16_or_default() as usize;
            for _ in 0..extra_cnt.min(256) {
                if r.is_eof() {
                    break;
                }
                let _k = r.read_string_or_default();
                let _v = r.read_string_or_default();
            }
            let effective_mid = if !key_mid.is_empty() { key_mid } else { val_mid };
            if !effective_mid.is_empty() || !phone.is_empty() || !name.is_empty() {
                users.push((
                    effective_mid,
                    GroupMemberInfo {
                        phone_number: phone,
                        client_name: name,
                        download_id: dlid,
                        role,
                    },
                ));
            }
        }

        let mut groups = Vec::new();

        // GroupChats: ArrayU16<RecoveredGroupChatInfo>
        let gcount = r.read_u16_or_default() as usize;
        for _ in 0..gcount.min(2048) {
            if r.is_eof() {
                break;
            }
            let group_id = r.read_u64_or_default();
            let group_name = r.read_string_or_default();
            let mcount = r.read_u16_or_default() as usize;
            let mut members = Vec::with_capacity(mcount.min(2048));
            for _ in 0..mcount.min(2048) {
                if r.is_eof() {
                    break;
                }
                let mid = r.read_string_or_default();
                let role = r.read_u8_or_default();
                if !mid.is_empty() {
                    members.push(RecoveredGroupChatMember { mid, role });
                }
            }
            let icon_download_id = r.read_string_or_default();
            let flags = r.read_u8_or_default();
            let group_role = r.read_u8_or_default();
            if group_id > 0 {
                groups.push(RecoveredGroupChat {
                    group_id,
                    group_name,
                    icon_download_id,
                    members,
                    flags,
                    group_role,
                    is_secure: false,
                });
            }
        }

        // SecureGroupChats: ArrayU16<RecoveredSecureGroupChatInfo>
        if !r.is_eof() {
            let scount = r.read_u16_or_default() as usize;
            for _ in 0..scount.min(2048) {
                if r.is_eof() {
                    break;
                }
                let group_id = r.read_u64_or_default();
                let mcount = r.read_u16_or_default() as usize;
                let mut members = Vec::with_capacity(mcount.min(2048));
                for _ in 0..mcount.min(2048) {
                    if r.is_eof() {
                        break;
                    }
                    let mid = r.read_string_or_default();
                    let role = r.read_u8_or_default();
                    if !mid.is_empty() {
                        members.push(RecoveredGroupChatMember { mid, role });
                    }
                }
                let flags = r.read_u8_or_default();
                let group_role = r.read_u8_or_default();
                if group_id > 0 {
                    groups.push(RecoveredGroupChat {
                        group_id,
                        group_name: String::new(),
                        icon_download_id: String::new(),
                        members,
                        flags,
                        group_role,
                        is_secure: true,
                    });
                }
            }
        }

        Ok(Self {
            status,
            seq,
            chunk_seq,
            last,
            users,
            groups,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RecoveredPublicAccount {
    pub public_chat_id: u64,
    pub public_account_id: String,
    pub group_type: u8,
    pub members: Vec<RecoveredGroupChatMember>,
    pub user_role: u8,
    pub user_flags: u16,
    pub watchers_count: u32,
    pub subscribers_count: u32,
    pub group_name: String,
    pub group_uri: String,
    pub icon_download_id: String,
    pub tag_line: String,
    pub category: String,
    pub webhook_exists: bool,
    pub crm_name: String,
}

#[derive(Debug, Clone)]
pub struct RecoverPublicAccountsReplyMsg {
    pub status: u8,
    pub seq: u32,
    pub chunk_seq: u8,
    pub last: bool,
    pub users: Vec<(String, GroupMemberInfo)>,
    pub public_accounts: Vec<RecoveredPublicAccount>,
}

impl RecoverPublicAccountsReplyMsg {
    /// Decodes `CRecoverPublicAccountsReplyMsg` (opcode 452 / `0x1c4`, `0x1412ac3a0` + `0x1411df360` + `0x141315880`).
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let status = r.read_u8_or_default();
        let seq = r.read_u32_or_default();
        let chunk_seq = r.read_u8_or_default();
        let last = r.read_i8_or_default() != 0;

        // Users: Map<MID: String, ChatUserInfo> (identical layout to 450)
        let mut users = Vec::new();
        let ucount = r.read_u16_or_default() as usize;
        for _ in 0..ucount.min(4096) {
            if r.is_eof() {
                break;
            }
            let key_mid = r.read_string_or_default();
            let val_mid = r.read_string_or_default();
            let _vid = r.read_string_or_default();
            let phone = r.read_string_or_default();
            let name = r.read_string_or_default();
            let dlid = r.read_string_or_default();
            let _enc_phone = r.read_string_or_default();
            let role = r.read_u8_or_default() as u32;
            let extra_cnt = r.read_u16_or_default() as usize;
            for _ in 0..extra_cnt.min(256) {
                if r.is_eof() {
                    break;
                }
                let _k = r.read_string_or_default();
                let _v = r.read_string_or_default();
            }
            let effective_mid = if !key_mid.is_empty() { key_mid } else { val_mid };
            if !effective_mid.is_empty() || !phone.is_empty() || !name.is_empty() {
                users.push((
                    effective_mid,
                    GroupMemberInfo {
                        phone_number: phone,
                        client_name: name,
                        download_id: dlid,
                        role,
                    },
                ));
            }
        }

        // PublicAccounts: ArrayU16<RecoveredPublicAccountInfo>
        let mut public_accounts = Vec::new();
        let pcount = r.read_u16_or_default() as usize;
        for _ in 0..pcount.min(2048) {
            if r.is_eof() {
                break;
            }
            let public_chat_id = r.read_u64_or_default();
            let public_account_id = r.read_string_or_default();
            let group_type = r.read_u8_or_default();
            let mcount = r.read_u16_or_default() as usize;
            let mut members = Vec::with_capacity(mcount.min(512));
            for _ in 0..mcount.min(512) {
                if r.is_eof() {
                    break;
                }
                let mid = r.read_string_or_default();
                let role = r.read_u8_or_default();
                if !mid.is_empty() {
                    members.push(RecoveredGroupChatMember { mid, role });
                }
            }
            let user_role = r.read_u8_or_default();
            let user_flags = r.read_u16_or_default();
            let watchers_count = r.read_u32_or_default();
            let subscribers_count = r.read_u32_or_default();
            let _last_msg_seq = r.read_u32_or_default();
            let _revision = r.read_u32_or_default();
            let group_name = r.read_string_or_default();
            let group_uri = r.read_string_or_default();
            let icon_download_id = r.read_string_or_default();
            let _bg_dlid = r.read_string_or_default();
            let tag_line = r.read_string_or_default();
            let tcount = r.read_u16_or_default() as usize;
            for _ in 0..tcount.min(128) {
                if r.is_eof() {
                    break;
                }
                let _ = r.read_string_or_default();
            }
            let _lat = r.read_i32_or_default();
            let _lon = r.read_i32_or_default();
            let _country = r.read_string_or_default();
            let _group_flags = r.read_u32_or_default();
            let category = r.read_string_or_default();
            let _sub_category = r.read_string_or_default();
            let _auth_token = r.read_string_or_default();
            let webhook_exists = r.read_i8_or_default() != 0;
            let _user_subscribe_state = r.read_u8_or_default();
            let _website = r.read_string_or_default();
            let _email = r.read_string_or_default();
            let jcount = r.read_u16_or_default() as usize;
            for _ in 0..jcount.min(64) {
                if r.is_eof() {
                    break;
                }
                let _icon = r.read_string_or_default();
                let _action = r.read_string_or_default();
                let _txt = r.read_string_or_default();
            }
            let crm_name = r.read_string_or_default();

            if public_chat_id > 0 || !public_account_id.is_empty() {
                public_accounts.push(RecoveredPublicAccount {
                    public_chat_id,
                    public_account_id,
                    group_type,
                    members,
                    user_role,
                    user_flags,
                    watchers_count,
                    subscribers_count,
                    group_name,
                    group_uri,
                    icon_download_id,
                    tag_line,
                    category,
                    webhook_exists,
                    crm_name,
                });
            }
        }

        Ok(Self {
            status,
            seq,
            chunk_seq,
            last,
            users,
            public_accounts,
        })
    }
}

#[derive(Debug, Clone)]
pub struct AddressBookContact {
    pub mid: String,
    pub vid: String,
    pub phone_number: String,
    pub client_name: String,
    pub download_id: String,
    pub flags: u32,
}

#[derive(Debug, Clone)]
pub struct AddressBookForSecondaryV2Msg {
    pub udid: [u8; 20],
    pub context: u32,
    pub contacts: Vec<AddressBookContact>,
    pub gen_num: u16,
    pub last_msg: i8,
    pub clear_all: i8,
    pub seq: u32,
}

impl AddressBookForSecondaryV2Msg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let udid = r.read_fixed::<20>()?;
        let context = r.read_u32_or_default();
        let count = r.read_u16_or_default() as usize;
        let mut contacts = Vec::with_capacity(count.min(4096));
        for _ in 0..count.min(4096) {
            if r.is_eof() {
                break;
            }
            let mid = r.read_string_or_default();
            let vid = r.read_string_or_default();
            let phone_number = r.read_string_or_default();
            let client_name = r.read_string_or_default();
            let _sort_name = r.read_string_or_default();
            let download_id = r.read_string_or_default();
            // MoreInfo: extended map/bytes — skip if length-prefixed
            if r.remaining() >= 2 {
                let more_count = r.read_u16_or_default() as usize;
                for _ in 0..more_count.min(64) {
                    let _k = r.read_u32_or_default();
                    let _v = r.read_string_or_default();
                }
            }
            let flags = r.read_u32_or_default();
            contacts.push(AddressBookContact {
                mid,
                vid,
                phone_number,
                client_name,
                download_id,
                flags,
            });
        }
        let gen_num = r.read_u16_or_default();
        let last_msg = r.read_i8_or_default();
        let clear_all = r.read_i8_or_default();
        let seq = r.read_u32_or_default();
        Ok(Self {
            udid,
            context,
            contacts,
            gen_num,
            last_msg,
            clear_all,
            seq,
        })
    }
}

#[derive(Debug, Clone)]
pub struct UserDetailV2 {
    pub phone_number: String,
    pub mid: String,
    pub vid: String,
    pub download_id: String,
    pub name: String,
    pub status: u8,
}

#[derive(Debug, Clone)]
pub struct GetUsersDetailsV2ReplyMsg {
    pub status: u32,
    pub seq: u32,
    pub users: Vec<UserDetailV2>,
}

impl GetUsersDetailsV2ReplyMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let status = r.read_u32_or_default();
        let seq = r.read_u32_or_default();
        let count = r.read_u16_or_default() as usize;
        let mut users = Vec::with_capacity(count.min(2048));
        for _ in 0..count.min(2048) {
            if r.is_eof() {
                break;
            }
            let phone_number = r.read_string_or_default();
            let mid = r.read_string_or_default();
            let vid = r.read_string_or_default();
            let download_id = r.read_string_or_default();
            let name = r.read_string_or_default();
            if r.remaining() >= 2 {
                let more_count = r.read_u16_or_default() as usize;
                for _ in 0..more_count.min(64) {
                    let _k = r.read_u32_or_default();
                    let _v = r.read_string_or_default();
                }
            }
            let ustatus = r.read_u8_or_default();
            users.push(UserDetailV2 {
                phone_number,
                mid,
                vid,
                download_id,
                name,
                status: ustatus,
            });
        }
        Ok(Self { status, seq, users })
    }
}

#[derive(Debug, Clone)]
pub struct PublicGroupUpdateItem {
    pub group_id: u64,
    pub group_name: String,
    pub icon_or_uri: String,
    pub flags: u8,
    pub timestamp_ms: i64,
}

#[derive(Debug, Clone)]
pub struct UpdatePublicGroupsMsg {
    pub most_recent_token: u64,
    pub groups: Vec<PublicGroupUpdateItem>,
}

impl UpdatePublicGroupsMsg {
    /// Decodes `CUpdatePublicGroupsMsg` (opcode 217, `sub_14134AD70` -> `sub_1413598C0` ->
    /// `sub_1413599D0` -> `sub_14029E1F0` -> `sub_1402023C0`).
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let mut groups = Vec::new();

        // 1. Filler: ArrayU16<sub_14029DCD0>
        let filler_count = r.read_u16_or_default() as usize;
        for _ in 0..filler_count.min(2048) {
            if r.is_eof() {
                break;
            }
            let group_id = r.read_u64_or_default();
            let _v1 = r.read_u32_or_default();
            let _v2 = r.read_u32_or_default();
            let _v3 = r.read_u32_or_default();
            let flags = r.read_u8_or_default();
            let group_name = r.read_string_or_default();
            let icon_or_uri = r.read_string_or_default();
            if group_id > 0 {
                groups.push(PublicGroupUpdateItem {
                    group_id,
                    group_name,
                    icon_or_uri,
                    flags,
                    timestamp_ms: 0,
                });
            }
        }

        // 2. UpdatedGroups: ArrayU16<sub_14029E1F0 + timestamp_sec: u64>
        if !r.is_eof() {
            let ug_count = r.read_u16_or_default() as usize;
            for _ in 0..ug_count.min(2048) {
                if r.is_eof() {
                    break;
                }
                let group_id = r.read_u64_or_default();
                let _v1 = r.read_u32_or_default();
                let _v2 = r.read_u32_or_default();
                let _v3 = r.read_u32_or_default();
                let flags = r.read_u8_or_default();
                let group_name = r.read_string_or_default();
                let icon_or_uri = r.read_string_or_default();
                let _extra_u64 = r.read_u64_or_default();
                let ts_sec = r.read_u64_or_default();
                if group_id > 0 {
                    groups.push(PublicGroupUpdateItem {
                        group_id,
                        group_name,
                        icon_or_uri,
                        flags,
                        timestamp_ms: (ts_sec.saturating_mul(1000)) as i64,
                    });
                }
            }
        }

        // 3. MostRecentToken: u64 (`sub_1413598C0`)
        let most_recent_token = if !r.is_eof() { r.read_u64_or_default() } else { 0 };

        // 4. ExtraFlags: ArrayU16<(u16, u8)> (`sub_14135C180`)
        if !r.is_eof() {
            let ef_count = r.read_u16_or_default() as usize;
            for _ in 0..ef_count.min(4096) {
                if r.remaining() < 3 {
                    break;
                }
                let _k = r.read_u16_or_default();
                let _v = r.read_u8_or_default();
            }
        }

        // 5. Group2Info: ArrayU16<sub_14029E1F0 + ts: u64 + u16 + String + Map<u32, String>> (`sub_1413599D0`)
        if !r.is_eof() {
            let g2_count = r.read_u16_or_default() as usize;
            for _ in 0..g2_count.min(2048) {
                if r.is_eof() {
                    break;
                }
                let group_id = r.read_u64_or_default();
                let _v1 = r.read_u32_or_default();
                let _v2 = r.read_u32_or_default();
                let _v3 = r.read_u32_or_default();
                let flags = r.read_u8_or_default();
                let group_name = r.read_string_or_default();
                let icon_or_uri = r.read_string_or_default();
                let _extra_u64 = r.read_u64_or_default();
                let ts_sec = r.read_u64_or_default();
                let _sub_type = r.read_u16_or_default();
                let _extra_str = r.read_string_or_default();
                let map_count = r.read_u16_or_default() as usize;
                for _ in 0..map_count.min(256) {
                    if r.is_eof() {
                        break;
                    }
                    let _mk = r.read_u32_or_default();
                    let _mv = r.read_string_or_default();
                }
                if group_id > 0 {
                    groups.push(PublicGroupUpdateItem {
                        group_id,
                        group_name,
                        icon_or_uri,
                        flags,
                        timestamp_ms: (ts_sec.saturating_mul(1000)) as i64,
                    });
                }
            }
        }

        Ok(Self {
            most_recent_token,
            groups,
        })
    }
}

/// `CGetDownloadDetailsMsg` (opcode 528 / `0x210`, `0x1411b1df0`):
/// Resolves legacy/numeric `ObjectID`s (`u64`) into real `0-02-...` `DownloadID`s + `BucketName`.
#[derive(Debug, Clone)]
pub struct MediaObjectRequest {
    pub object_id: u64,
    pub media_type: u8,
    pub group_type: u8,
}

pub fn encode_get_download_details(seq: u32, items: &[MediaObjectRequest]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u32(seq);
    w.write_u16(items.len().min(u16::MAX as usize) as u16);
    for it in items.iter().take(u16::MAX as usize) {
        w.write_u64(it.object_id);
        w.write_u8(it.media_type);
        w.write_u8(it.group_type);
    }
    w.into_bytes()
}

#[derive(Debug, Clone)]
pub struct DownloadDetailsItem {
    pub object_id: u64,
    pub download_id: String,
    pub bucket_name: String,
}

/// `CGetDownloadDetailsReplyMsg` (opcode 529 / `0x211`, `0x1411e2800`).
#[derive(Debug, Clone)]
pub struct GetDownloadDetailsReplyMsg {
    pub seq: u32,
    pub status: u32,
    pub items: Vec<DownloadDetailsItem>,
}

impl GetDownloadDetailsReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let seq = r.read_u32()?;
        let status = r.read_u32_or_default();
        let count = r.read_u16_or_default() as usize;
        let mut items = Vec::with_capacity(count.min(256));
        for _ in 0..count.min(512) {
            if r.is_eof() {
                break;
            }
            let object_id = r.read_u64_or_default();
            let download_id = r.read_string_or_default();
            let bucket_name = r.read_string_or_default();
            if object_id > 0 {
                items.push(DownloadDetailsItem {
                    object_id,
                    download_id,
                    bucket_name,
                });
            }
        }
        Ok(Self { seq, status, items })
    }
}

/// `CDeleteMessageMsg` (opcode 360 / `0x168`).
pub fn encode_delete_message(
    udid: &[u8; 20],
    seq: u32,
    peer_phone: &str,
    group_id: u64,
    message_token: u64,
    chat_type: u16,
    is_silent: bool,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u32(seq);
    w.write_string(peer_phone);
    w.write_u64(group_id);
    w.write_u64(message_token);
    w.write_u16(chat_type);
    w.write_u8(if is_silent { 1 } else { 0 });
    w.into_bytes()
}

/// `CDeleteMessageReplyMsg` (opcode 361 / `0x169`).
#[derive(Debug, Clone)]
pub struct DeleteMessageReplyMsg {
    pub seq: u32,
    pub message_token: u64,
    pub status: u8,
}

impl DeleteMessageReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let _udid = r.read_fixed::<20>()?;
        let seq = r.read_u32()?;
        let message_token = r.read_u64_or_default();
        let status = r.read_u8_or_default();
        Ok(Self {
            seq,
            message_token,
            status,
        })
    }
}

/// `CDeletedMessageMsg` (opcode 362 / `0x16a`).
#[derive(Debug, Clone)]
pub struct DeletedMessageMsg {
    pub message_token: u64,
    pub group_id: u64,
}

impl DeletedMessageMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let _udid = r.read_fixed::<20>()?;
        let message_token = r.read_u64()?;
        let group_id = r.read_u64_or_default();
        Ok(Self {
            message_token,
            group_id,
        })
    }
}

/// `CDeletedMessageAckMsg` (opcode 363 / `0x16b`).
pub fn encode_deleted_message_ack(udid: &[u8; 20], message_token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(message_token);
    w.into_bytes()
}

/// `CConversationSynchedMsg` (opcode 164) — incoming read-receipt sync.
#[derive(Debug, Clone)]
pub struct ConversationSynchedMsg {
    pub peer_number: String,
    pub last_message_token: u64,
}

impl ConversationSynchedMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let _udid = r.read_fixed::<20>()?;
        let peer_number = r.read_string_or_default();
        let last_message_token = r.read_u64_or_default();
        Ok(Self {
            peer_number,
            last_message_token,
        })
    }
}

/// `CGetLastOnlineMsg` (opcode 158 / `0x9e`).
pub fn encode_get_last_online(udid: &[u8; 20], phones: &[String], seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string_array_u16(phones);
    w.write_u32(seq);
    w.into_bytes()
}

#[derive(Debug, Clone)]
pub struct LastOnlineEntry {
    pub phone: String,
    pub is_online: bool,
    pub last_online_ms: i64,
}

/// `CGetLastOnlineReplyMsg` (opcode 159 / `0x9f`).
#[derive(Debug, Clone)]
pub struct GetLastOnlineReplyMsg {
    pub entries: Vec<LastOnlineEntry>,
    pub seq: u32,
    pub status: u8,
}

impl GetLastOnlineReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let _udid = r.read_fixed::<20>()?;
        let count = r.read_u16_or_default() as usize;
        let mut entries = Vec::with_capacity(count.min(256));
        for _ in 0..count.min(256) {
            if r.is_eof() {
                break;
            }
            let phone = r.read_string_or_default();
            let is_online = r.read_u8_or_default() != 0;
            let raw_ts = r.read_u64_or_default();
            let last_online_ms = if raw_ts > 100_000_000_000 {
                raw_ts as i64
            } else {
                (raw_ts.saturating_mul(1000)) as i64
            };
            if !phone.is_empty() {
                entries.push(LastOnlineEntry {
                    phone,
                    is_online,
                    last_online_ms,
                });
            }
        }
        let seq = r.read_u32_or_default();
        let status = r.read_u8_or_default();
        Ok(Self {
            entries,
            seq,
            status,
        })
    }
}

/// `CUpdateMuteGroupsMsg` (opcode 734 / `0x2de`).
pub fn encode_update_mute_groups(seq: u32, muted_group_ids: &[u64]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u32(seq);
    w.write_u64_array_u16(muted_group_ids);
    w.into_bytes()
}

/// `CCreateGroupMsg` (opcode 97 / `0x61`).
pub fn encode_create_group(udid: &[u8; 20], name: &str, members: &[String], seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string(name);
    w.write_string_array_u16(members);
    w.write_u32(seq);
    w.write_u8(1); // GroupType = regular group
    w.into_bytes()
}

/// `CCreateGroupReplyMsg` (opcode 98 / `0x62`).
#[derive(Debug, Clone)]
pub struct CreateGroupReplyMsg {
    pub group_id: u64,
    pub seq: u32,
    pub status: u8,
}

impl CreateGroupReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let _udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64_or_default();
        let seq = r.read_u32_or_default();
        let status = r.read_u8_or_default();
        Ok(Self {
            group_id,
            seq,
            status,
        })
    }
}

/// `CGroupAddMembersMsg` (opcode 204 / `0xcc`).
pub fn encode_group_add_members(
    udid: &[u8; 20],
    group_id: u64,
    seq: u32,
    phones: &[String],
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.write_u16(phones.len().min(u16::MAX as usize) as u16);
    for p in phones.iter().take(u16::MAX as usize) {
        w.write_string(p);
        w.write_u32(1); // member role
    }
    w.write_u16(0); // ChatType
    w.into_bytes()
}

/// `CGroupRemoveMembersMsg` (opcode 295 / `0x127`).
pub fn encode_group_remove_members(
    udid: &[u8; 20],
    group_id: u64,
    seq: u32,
    phones: &[String],
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.write_string_array_u16(phones);
    w.into_bytes()
}

/// `CGroupLeaveMsg` (opcode 108 / `0x6c`).
pub fn encode_group_leave(udid: &[u8; 20], group_id: u64, seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.write_u8(0); // isSilent
    w.into_bytes()
}

/// `CChangeGroupAttributesMsg` (opcode 220 / `0xdc`) — rename group.
pub fn encode_change_group_name(
    udid: &[u8; 20],
    group_id: u64,
    new_name: &str,
    seq: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.write_string(new_name);
    w.write_string(""); // GroupUri
    w.write_string(""); // IconDownloadID
    w.write_string(""); // BackgroundDownloadID
    w.write_string(""); // TagLine
    w.write_u16(0); // Tags
    w.write_i32(0); // lon
    w.write_i32(0); // lat
    w.write_string(""); // Country
    w.write_u32(1); // flags: name changed
    w.into_bytes()
}

/// `CUpdateBlockListMsg` (opcode 218 / `0xda`).
pub fn encode_update_block_list(udid: &[u8; 20], seq: u32, blocked_numbers: &[String]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u32(seq);
    w.write_string_array_u16(blocked_numbers);
    w.write_u16(blocked_numbers.len().min(u16::MAX as usize) as u16);
    for num in blocked_numbers.iter().take(u16::MAX as usize) {
        w.write_string(num);
        w.write_u8(1);
    }
    w.into_bytes()
}

/// `CSendActionToBotMsg` (opcode 515 / `0x203`).
pub fn encode_send_action_to_bot(pa_id: &str, seq: u32, msg_info: &str) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_string(pa_id);
    w.write_u32(0); // Flags
    w.write_u32(seq);
    w.write_string(msg_info);
    w.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_history_request_json_matches_viber_format() {
        let udid = [0xABu8; 20];
        let full = sync_history_request_json(&udid, None);
        let v: serde_json::Value = serde_json::from_str(&full).unwrap();
        assert_eq!(v["Type"], "SyncHistory");
        assert_eq!(v["Action"], "Request");
        assert_eq!(v["MyNotes"], true);
        assert_eq!(v["SecondaryID"], hex::encode(udid));
        assert!(v.get("FromToken").is_none());

        let inc = sync_history_request_json(&udid, Some(6_314_423_432_644_938_732));
        let vi: serde_json::Value = serde_json::from_str(&inc).unwrap();
        assert_eq!(vi["FromToken"], "6314423432644938732");
    }

    #[test]
    fn secure_login_places_proto_ver_before_sys_type() {
        let udid = [0x33u8; 20];
        let buf = encode_secure_login(0, &udid, SYSTEM_TYPE_WINDOWS_DESKTOP);
        assert_eq!(buf.len(), 84);
        assert_eq!(buf[24], 7);
        assert_eq!(u16::from_le_bytes([buf[61], buf[62]]), PROTOCOL_VERSION);
        assert_eq!(
            u16::from_le_bytes([buf[71], buf[72]]),
            SYSTEM_TYPE_WINDOWS_DESKTOP
        );
        let ts = u64::from_le_bytes(buf[76..84].try_into().unwrap());
        assert!(ts > 1_000_000_000_000, "timestamp must be in milliseconds");
    }

    #[test]
    fn login_response_places_sys_features_after_last_token() {
        let udid = [0x11u8; 20];
        let mac = [0x22u8; 32];
        let buf = encode_login_response(
            &udid,
            SYSTEM_TYPE_WINDOWS_DESKTOP,
            &mac,
            &[0u8; 32],
            &[0u8; 64],
        );
        let needle = DEFAULT_SYS_FEATURES.to_le_bytes();
        let pos = buf
            .windows(4)
            .position(|w| w == needle)
            .expect("DEFAULT_SYS_FEATURES must appear in CLoginResponseMsg");
        // Immediately preceded by 8-byte zero last_received_message_token and 4-byte zero tail
        assert!(pos >= 12);
        assert_eq!(&buf[pos - 12..pos], &[0u8; 12]);
    }

    #[test]
    fn update_public_groups_decodes_group2_and_updated() {
        let mut w = Writer::new();
        w.write_raw(&[0xAAu8; 20]); // udid
        w.write_u16(0); // filler count
        w.write_u16(1); // updated groups count
        w.write_u64(12345); // group_id
        w.write_u32(1);
        w.write_u32(2);
        w.write_u32(3);
        w.write_u8(7);
        w.write_string("Test Channel");
        w.write_string("icon-1");
        w.write_u64(0);
        w.write_u64(1_700_000_000);
        w.write_u64(99999); // most_recent_token
        w.write_u16(0); // extra_flags
        w.write_u16(1); // group2_info count
        w.write_u64(67890);
        w.write_u32(0);
        w.write_u32(0);
        w.write_u32(0);
        w.write_u8(2);
        w.write_string("Community 2");
        w.write_string("icon-2");
        w.write_u64(0);
        w.write_u64(1_700_000_100);
        w.write_u16(1); // sub_type
        w.write_string("");
        w.write_u16(0); // map_count
        let decoded = UpdatePublicGroupsMsg::decode(&w.into_bytes()).expect("decode 217");
        assert_eq!(decoded.most_recent_token, 99999);
        assert_eq!(decoded.groups.len(), 2);
        assert_eq!(decoded.groups[0].group_id, 12345);
        assert_eq!(decoded.groups[0].group_name, "Test Channel");
        assert_eq!(decoded.groups[1].group_id, 67890);
        assert_eq!(decoded.groups[1].group_name, "Community 2");
    }

    #[test]
    fn sync_history_json_and_group_changed_ack_match_wire_spec() {
        let udid = [0xABu8; 20];
        let hex_u = "ab".repeat(20);
        assert_eq!(
            sync_history_handshake_json(&udid),
            format!(r#"{{"Action":"Handshake","SecondaryID":"{hex_u}","Type":"SyncHistory"}}"#)
        );
        assert_eq!(
            sync_history_canceled_json(&udid),
            format!(r#"{{"Action":"Canceled","SecondaryID":"{hex_u}","Type":"SyncHistory"}}"#)
        );
        assert_eq!(
            sync_history_request_json(&udid, None),
            format!(r#"{{"Action":"Request","MyNotes":true,"SecondaryID":"{hex_u}","Type":"SyncHistory"}}"#)
        );
        assert_eq!(
            sync_history_request_json(&udid, Some(1)),
            format!(r#"{{"Action":"Request","FromToken":"1","MyNotes":true,"SecondaryID":"{hex_u}","Type":"SyncHistory"}}"#)
        );
        let ack = encode_group_changed_ack(123, 456, 7);
        assert_eq!(ack.len(), 18);
        assert_eq!(u64::from_le_bytes(ack[0..8].try_into().unwrap()), 123);
        assert_eq!(u64::from_le_bytes(ack[8..16].try_into().unwrap()), 456);
        assert_eq!(u16::from_le_bytes(ack[16..18].try_into().unwrap()), 7);
    }

    #[test]
    fn get_download_details_roundtrip_wire_layout() {
        let req = encode_get_download_details(
            42,
            &[MediaObjectRequest {
                object_id: 186_743_626_283_790_857,
                media_type: 1,
                group_type: 0,
            }],
        );
        assert_eq!(req.len(), 4 + 2 + 8 + 1 + 1);
        let mut w = Writer::new();
        w.write_u32(42);
        w.write_u32(0);
        w.write_u16(1);
        w.write_u64(186_743_626_283_790_857);
        w.write_string("0-02-05-abcdef");
        w.write_string("");
        let rep = GetDownloadDetailsReplyMsg::decode(&w.into_bytes()).expect("decode 529");
        assert_eq!(rep.seq, 42);
        assert_eq!(rep.status, 0);
        assert_eq!(rep.items.len(), 1);
        assert_eq!(rep.items[0].object_id, 186_743_626_283_790_857);
        assert_eq!(rep.items[0].download_id, "0-02-05-abcdef");
    }

    #[test]
    fn send_message_and_group_include_large_thumbnail_and_msg_info() {
        let udid = [0x11u8; 20];
        let dm = encode_send_message(&udid, "+375291234567", "hi", 7, 0, "", "");
        assert_eq!(dm.len(), 123);
        let gm = encode_send_group_message(&udid, 12345, 8, "hi", 0, "", "");
        assert_eq!(gm.len(), 129);
    }

    #[test]
    fn delete_message_places_group_id_before_message_token() {
        let udid = [0x22u8; 20];
        let gid = 0x1122_3344_5566_7788u64;
        let tok = 0x8877_6655_4433_2211u64;
        let buf = encode_delete_message(&udid, 99, "", gid, tok, 0, false);
        let mut r = Reader::new(&buf);
        assert_eq!(r.read_fixed::<20>().unwrap(), udid);
        assert_eq!(r.read_u32().unwrap(), 99);
        assert_eq!(r.read_string_or_default(), "");
        assert_eq!(r.read_u64().unwrap(), gid);
        assert_eq!(r.read_u64().unwrap(), tok);
        assert_eq!(r.read_u16().unwrap(), 0);
        assert_eq!(r.read_u8().unwrap(), 0);
        assert!(r.is_eof());
    }

    #[test]
    fn end2end_recv_secure_group_312_and_inner_plaintext_decode() {
        let mut w = Writer::new();
        w.write_u32(1013104687); // sender_cid
        w.write_string("mid_sender=="); // sender_mid
        w.write_u32(0x10); // flags
        w.write_u64(6314578915003559282); // message_token
        w.write_u64(6011445439423341087); // group_id
        w.write_u64(1797610000000); // server_time
        w.write_u8(0); // media_type
        w.write_string(""); // bucket_name
        w.write_string(""); // download_id
        w.write_string("Egor"); // client_name
        w.write_u64(1797610000000); // time_sent
        w.write_u32(74); // message_seq
        w.write_u32(0x55AA1234); // nonce_lo
        w.write_u32(4872); // group_ratchet_counter
        w.write_u32(4); // encrypted_data len
        w.write_raw(&[1, 2, 3, 4]);
        w.write_raw(&[0xAAu8; 16]); // data_tag
        w.write_bytes_u16(&[]); // encrypted_thumb
        w.write_raw(&[0xBBu8; 16]); // thumb_tag

        let msg = End2EndRecvSecureGroupMsg::decode(&w.into_bytes()).expect("decode 312");
        assert_eq!(msg.sender_cid, 1013104687);
        assert_eq!(msg.sender_mid, "mid_sender==");
        assert_eq!(msg.group_id, 6011445439423341087);
        assert_eq!(msg.message_token, 6314578915003559282);
        assert_eq!(msg.group_ratchet_counter, 4872);
        assert_eq!(msg.encrypted_data, vec![1, 2, 3, 4]);
        assert_eq!(msg.data_tag, [0xAAu8; 16]);

        let mut iw = Writer::new();
        iw.write_string("Привет!");
        iw.write_u64(1797610000); // seconds
        iw.write_i32(275667); // lon
        iw.write_i32(539006); // lat
        iw.write_u32(12); // duration
        iw.write_u32(0); // upload_duration
        iw.write_string(r#"{"quotedMessage":{"text":"hi"}}"#);
        let inner = SecureGroupInnerPlaintext::decode(&iw.into_bytes());
        assert_eq!(inner.text, "Привет!");
        assert_eq!(inner.time_sent_ms, 1797610000000);
        assert_eq!(inner.lon, 275667);
        assert_eq!(inner.lat, 539006);
        assert_eq!(inner.duration, 12);
        assert!(inner.msg_info.contains("quotedMessage"));

        let ack = encode_message_received_ack_with_status(123456, 6);
        assert_eq!(ack.len(), 23); // 14 header + 3 empty NUL-terminated strings (`0x141134e50` + `0x141131800`)
        assert_eq!(u64::from_le_bytes(ack[0..8].try_into().unwrap()), 123456);
        assert_eq!(u16::from_le_bytes(ack[10..12].try_into().unwrap()), 6);
    }

    #[test]
    fn decode_end2end_recv_secure_msg_306_and_enc_params() {
        let mut w = Writer::new();
        w.write_raw(&[0x11u8; 20]); // to_udid
        w.write_u64(6315057533417450196); // message_token
        w.write_u32(42); // message_seq
        w.write_string("+375291112233"); // origin_phone_number
        w.write_u32(1274476457); // sender_cid
        w.write_u32(0x1000); // flags
        w.write_u8(1); // media_type = Photo
        w.write_string("0-02-abc123"); // download_id (`+88`)
        w.write_string("viber-media"); // bucket_name (`+120`)
        w.write_string("Alice"); // client_name (`+152`)
        w.write_u64(1797681000); // server_time_secs
        w.write_raw(&[0x22u8; 56]); // ratchet
        w.write_bytes_u16(&[0x33u8; 12]); // encrypted_data
        w.write_raw(&[0x44u8; 16]); // data_tag
        w.write_bytes_u16(&[0x55u8; 8]); // encrypted_thumb
        w.write_raw(&[0x66u8; 16]); // thumb_tag
        w.write_u16(0); // chat_type
        w.write_u32(0); // timebomb
        w.write_string("peer_emid=="); // peer_emid
        w.write_string(""); // extra_str

        let msg = End2EndRecvSecureMsg::decode(&w.into_bytes()).expect("decode 306");
        assert_eq!(msg.message_token, 6315057533417450196);
        assert_eq!(msg.sender_cid, 1274476457);
        assert_eq!(msg.media_type, 1);
        assert_eq!(msg.download_id, "0-02-abc123");
        assert_eq!(msg.bucket_name, "viber-media");
        assert_eq!(msg.client_name, "Alice");
        assert_eq!(msg.server_time, 1797681000 * 1000);
        assert_eq!(msg.encrypted_data.len(), 12);
        assert_eq!(msg.encrypted_thumb.len(), 8);
        assert_eq!(msg.peer_emid, "peer_emid==");

        let mut iw = Writer::new();
        iw.write_string("Check this photo");
        iw.write_u64(1797681000);
        iw.write_i32(0);
        iw.write_i32(0);
        iw.write_u32(0);
        iw.write_u32(0);
        iw.write_string("{}");
        iw.write_raw(&[0xAAu8; 16]); // media enc key
        iw.write_raw(&[0xBBu8; 16]); // media enc tag
        iw.write_u16(1); // media enc flags
        let inner = SecureGroupInnerPlaintext::decode(&iw.into_bytes());
        assert_eq!(inner.text, "Check this photo");
        assert_eq!(inner.enc_key, [0xAAu8; 16]);
        assert_eq!(inner.enc_tag, [0xBBu8; 16]);
        assert_eq!(inner.enc_flags, 1);
        assert_eq!(inner.enc_params_hex().len(), 68);
    }
}
