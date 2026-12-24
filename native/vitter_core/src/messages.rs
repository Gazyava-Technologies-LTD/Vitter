//! Wire encoders and decoders for Viber SN protocol messages (v29.9.2 / protocol_ver = 51).
//!
//! Every field order and primitive size matches `Viber.exe` 29.9.2 (`SimpleRTTI` + hand-coded parsers).

use std::time::{SystemTime, UNIX_EPOCH};

use crate::codec::{CodecError, Reader, Writer};
use crate::web_api::{current_os_name, current_os_version, PROTOCOL_VERSION, VIBER_DESKTOP_VERSION};

// ---- Opcodes (all non-call Viber SN protocol opcodes from Viber.exe 29.9.2) ----
pub const OP_LOGIN_REPLY: u16 = 2;
pub const OP_DISCONNECT_NOTIFICATION: u16 = 5;
pub const OP_KEEP_ALIVE: u16 = 6;
pub const OP_KEEP_ALIVE_REPLY: u16 = 7;
pub const OP_ON_CLICK: u16 = 8;
pub const OP_SERVER_EVENT: u16 = 10;
pub const OP_ON_CLICK_REPLY: u16 = 19;
pub const OP_IS_REGISTERED_REPLY: u16 = 28;
pub const OP_USER_IS_TYPING: u16 = 42;
pub const OP_SEND_USER_IS_TYPING: u16 = 43;
pub const OP_SEND_STATISTICS: u16 = 51;
pub const OP_CHANGE_SETTINGS: u16 = 52;
pub const OP_REGISTERED_NUMBERS: u16 = 57;
pub const OP_REGISTERED_NUMBERS_ACK: u16 = 58;
pub const OP_UNREGISTERED_NUMBER: u16 = 59;
pub const OP_PUSH_ACK: u16 = 64;
pub const OP_IS_REGISTERED_NUMBER: u16 = 67;
pub const OP_IS_REGISTERED_NUMBER_REPLY: u16 = 68;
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
pub const OP_GROUP_ADD_MEMBER: u16 = 106;
pub const OP_GROUP_ADD_MEMBER_REPLY: u16 = 107;
pub const OP_GROUP_LEAVE: u16 = 108;
pub const OP_GROUP_LEAVE_REPLY: u16 = 109;
pub const OP_SERVER_CONFIG_UPDATE: u16 = 113;
pub const OP_GROUP_CHANGED: u16 = 114;
pub const OP_GROUP_CHANGED_ACK: u16 = 115;
pub const OP_UPDATE_USER_PHOTO: u16 = 117;
pub const OP_UPDATE_USER_PHOTO_REPLY: u16 = 118;
pub const OP_SESSION_SYNC_NOTIFY: u16 = 120;
pub const OP_MESSAGES_SYNCHED_ACK: u16 = 128;
pub const OP_SYNC_GROUP: u16 = 129;
pub const OP_SYNC_GROUP_REPLY: u16 = 130;
pub const OP_GROUP_SYNCHED_ACK: u16 = 131;
pub const OP_GET_RECENT_MESSAGES_REPLY: u16 = 134;
pub const OP_CHANGE_GROUP_SETTINGS: u16 = 135;
pub const OP_CHANGE_GROUP_SETTINGS_REPLY: u16 = 136;
pub const OP_MESSAGES_SYNCHED: u16 = 137;
pub const OP_GROUP_SYNCHED: u16 = 138;
pub const OP_SYNC_MESSAGES_REPLY: u16 = 144;
pub const OP_CHANGE_CONVERSATION_SETTINGS: u16 = 153;
pub const OP_CHANGE_CONVERSATION_SETTINGS_REPLY: u16 = 154;
pub const OP_GET_LAST_ONLINE: u16 = 158;
pub const OP_GET_LAST_ONLINE_REPLY: u16 = 159;
pub const OP_UPDATE_SELF_USER_DETAILS: u16 = 161;
pub const OP_UPDATE_SELF_USER_DETAILS_ACK: u16 = 162;
pub const OP_SYNC_CONVERSATION: u16 = 163;
pub const OP_SYNC_CONVERSATION_REPLY: u16 = 164;
pub const OP_CONVERSATION_SYNCHED_ACK: u16 = 165;
pub const OP_CONVERSATION_SYNCHED: u16 = 166;
pub const OP_SECONDARY_REGISTERED_NOTIFY: u16 = 170;
pub const OP_ADDRESS_BOOK_FOR_SECONDARY_ACK: u16 = 171;
pub const OP_BILLING_TOKEN: u16 = 175;
pub const OP_BILLING_TOKEN_REPLY: u16 = 176;
pub const OP_CHANGE_LAST_ONLINE_SETTINGS: u16 = 179;
pub const OP_CHANGE_LAST_ONLINE_SETTINGS_REPLY: u16 = 180;
pub const OP_RECOVER_GROUPS: u16 = 184;
pub const OP_RECOVER_GROUPS_REPLY: u16 = 185;
pub const OP_CHANGE_READ_NOTIFICATIONS_SETTINGS_REPLY: u16 = 190;
pub const OP_SECONDARY_UNREGISTERED_NOTIFY: u16 = 191;
pub const OP_BLOCK_GROUP_INVITE_REPLY: u16 = 195;
pub const OP_GROUP_ADD_MEMBERS: u16 = 204;
pub const OP_GROUP_ADD_MEMBERS_REPLY: u16 = 205;
pub const OP_VALIDATE_GROUP_URI: u16 = 206;
pub const OP_VALIDATE_GROUP_URI_REPLY: u16 = 207;
pub const OP_GROUP_ADD_WATCHERS: u16 = 208;
pub const OP_GROUP_ADD_WATCHERS_REPLY: u16 = 209;
pub const OP_SEND_ACTION_ON_PG: u16 = 211;
pub const OP_SEND_ACTION_ON_PG_REPLY: u16 = 212;
pub const OP_SYNC_ACTION_ON_PG: u16 = 213;
pub const OP_SYNC_ACTION_ON_PG_ACK: u16 = 214;
pub const OP_AUTHENTICATE_APP: u16 = 215;
pub const OP_AUTHENTICATE_APP_REPLY: u16 = 216;
pub const OP_UPDATE_PUBLIC_GROUPS: u16 = 217;
pub const OP_UPDATE_BLOCK_LIST: u16 = 218;
pub const OP_UPDATE_BLOCK_LIST_REPLY: u16 = 219;
pub const OP_CHANGE_GROUP_ATTRIBUTES: u16 = 220;
pub const OP_CHANGE_GROUP_ATTRIBUTES_REPLY: u16 = 221;
pub const OP_PG_MESSAGE_RECEIVED: u16 = 222;
pub const OP_PG_CHANGE_RECEIVED: u16 = 223;
pub const OP_GET_PUBLIC_GROUP_INFO: u16 = 226;
pub const OP_GET_PUBLIC_GROUP_INFO_REPLY: u16 = 227;
pub const OP_SEND_PUBLIC_GROUP_INVITE_REPLY: u16 = 242;
pub const OP_GET_USER_ACTIVITY_REPLY: u16 = 253;
pub const OP_SEND_MESSAGE_REPLY_ACK: u16 = 254;
pub const OP_CHANGE_USER_ACTIVITY_SETTINGS_REPLY: u16 = 256;
pub const OP_GET_USER_APPS_REPLY: u16 = 258;
pub const OP_WEB_NOTIFICATION: u16 = 259;
pub const OP_WEB_NOTIFICATION_ACK: u16 = 260;
pub const OP_UPDATE_UNSAVED_CONTACT_DETAILS: u16 = 265;
pub const OP_UPDATE_UNSAVED_CONTACT_DETAILS_ACK: u16 = 266;
pub const OP_DELETE_GLOBAL_MESSAGE_REPLY: u16 = 269;
pub const OP_GROUP_REMOVE_MEMBERS_REPLY: u16 = 271;
pub const OP_SHARE_DELTA_ADDRESS_BOOK_REPLY: u16 = 279;
pub const OP_ADDRESS_BOOK_DELTA_NOTIFY: u16 = 280;
pub const OP_ADDRESS_BOOK_DELTA_UPDATE_ACK: u16 = 281;
pub const OP_SECURE_SECONDARY_REQUEST: u16 = 283;
pub const OP_SECURE_SECONDARY_STATUS: u16 = 286;
pub const OP_SECURE_SECONDARY_REPLY: u16 = 287;
pub const OP_SECURE_PRIMARY_NOTIFY: u16 = 290;
pub const OP_SECURE_SECRET_SYNC_IND: u16 = 291;
pub const OP_SECURE_SECRET_SYNC_ACK: u16 = 292;
pub const OP_GROUP_REMOVE_MEMBERS: u16 = 295;
pub const OP_SECURE_ACTIVATION_CODE_RECEIVE: u16 = 296;
pub const OP_SECURE_ACTIVATION_CODE_ACK: u16 = 297;
pub const OP_SECURE_SECONDARY_UPGRADE_REPLY: u16 = 299;
pub const OP_SHARE_PREKEYS: u16 = 301;
pub const OP_END2END_RECV_START_SESSION: u16 = 305;
pub const OP_END2END_RECV_SECURE_MSG: u16 = 306;
pub const OP_END2END_RECV_SECURE_GROUP_MSG: u16 = 312;
pub const OP_SHARE_PREKEYS_REQUEST: u16 = 319;
pub const OP_END2END_KEY_SYNC_1: u16 = 321;
pub const OP_END2END_KEY_SYNC_2: u16 = 323;
pub const OP_END2END_RECV_START_SESSION_ACK: u16 = 324;
pub const OP_END2END_UNSECURE_GROUP_REPLY: u16 = 327;
pub const OP_END2END_SECURE_PLAIN_GROUP_REPLY: u16 = 329;
pub const OP_LIKE_GROUP_MESSAGE: u16 = 335;
pub const OP_GROUP_MESSAGE_LIKE: u16 = 337;
pub const OP_GROUP_MESSAGE_LIKE_ACK: u16 = 338;
pub const OP_SECONDARY_DEVICE_NOTIFY: u16 = 341;
pub const OP_SECONDARY_CONTACT_SHARED: u16 = 342;
pub const OP_END2END_SESSION_NOTIFY: u16 = 345;
pub const OP_SYNC_PEER_TRUST_TIMESTAMP_ACK: u16 = 347;
pub const OP_END2END_INITIATE_SECONDARY_SYNC: u16 = 350;
pub const OP_END2END_INITIATE_SECONDARY_SYNC_REPLY: u16 = 351;
pub const OP_END2END_SECONDARY_SYNC_STATUS: u16 = 353;
pub const OP_END2END_TRUST_NOTIFY: u16 = 357;
pub const OP_DELETE_MESSAGE: u16 = 360;
pub const OP_DELETE_MESSAGE_REPLY: u16 = 361;
pub const OP_DELETED_MESSAGE: u16 = 362;
pub const OP_DELETED_MESSAGE_ACK: u16 = 363;
pub const OP_SEND_BANNER_TO_CLIENT: u16 = 369;
pub const OP_SEND_BANNER_TO_CLIENT_ACK: u16 = 370;
pub const OP_GET_PERSONAL_PROFILE_REPLY: u16 = 372;
pub const OP_QUERY_DEST_OPERATION_SUPPORT_REPLY: u16 = 374;
pub const OP_SYNC_PEER_TRUST_TIMESTAMP_RECV: u16 = 382;
pub const OP_GET_SECONDARY_DEVICE_DETAILS_REPLY: u16 = 384;
pub const OP_GET_APP_DETAILS: u16 = 398;
pub const OP_GET_APP_DETAILS_REPLY: u16 = 399;
pub const OP_ADDRESS_BOOK_FOR_SECONDARY_V2: u16 = 410;
pub const OP_GET_USERS_DETAILS_V2: u16 = 412;
pub const OP_GET_USERS_DETAILS_V2_REPLY: u16 = 413;
pub const OP_ADDRESS_BOOK_DELTA_UPDATE_V2: u16 = 423;
pub const OP_GET_PUBLIC_ACCOUNT_INFO_ALT_REPLY: u16 = 425;
pub const OP_GET_PUBLIC_ACCOUNT_INFO: u16 = 428;
pub const OP_GET_PUBLIC_ACCOUNT_INFO_REPLY: u16 = 429;
pub const OP_PUBLIC_ACCOUNT_SUBSCRIBER_UPDATE_REPLY: u16 = 431;
pub const OP_REFRESH_PUBLIC_ACCOUNT_TOKEN_REPLY: u16 = 433;
pub const OP_SEND_CONVERSATION_STATUS_REPLY: u16 = 435;
pub const OP_RECOVER_CHATS_EXT_REPLY: u16 = 448;
pub const OP_RECOVER_GROUP_CHATS: u16 = 449;
pub const OP_RECOVER_GROUP_CHATS_REPLY: u16 = 450;
pub const OP_RECOVER_PUBLIC_ACCOUNTS: u16 = 451;
pub const OP_RECOVER_PUBLIC_ACCOUNTS_REPLY: u16 = 452;
pub const OP_VALIDATE_PUBLIC_ACCOUNT_FIELDS_REPLY: u16 = 459;
pub const OP_PUBLIC_ACCOUNT_NOTIFY: u16 = 461;
pub const OP_LATE_ERROR_ON_RECEIVED_MESSAGE_REPLY: u16 = 472;
pub const OP_SECRET_CHAT_SEND_EVENT_REPLY: u16 = 479;
pub const OP_SECRET_CHAT_RECEIVED_EVENT: u16 = 480;
pub const OP_SECRET_CHAT_RECEIVED_EVENT_ACK: u16 = 481;
pub const OP_SYNC_DATA_TO_MY_DEVICES: u16 = 483;
pub const OP_SYNC_DATA_TO_MY_DEVICES_REPLY_1: u16 = 484;
pub const OP_SYNC_DATA_TO_MY_DEVICES_REPLY_2: u16 = 485;
pub const OP_SYNC_DATA_TO_MY_DEVICES_REPLY_3: u16 = 486;
pub const OP_CREATE_GROUP_INVITE_REPLY: u16 = 488;
pub const OP_ACCEPT_GROUP_INVITE_REPLY: u16 = 490;
pub const OP_REVOKE_GROUP_INVITE_REPLY: u16 = 494;
pub const OP_GROUP_INVITE_NOTIFY_1: u16 = 496;
pub const OP_GROUP_INVITE_NOTIFY_2: u16 = 498;
pub const OP_REGISTER_VIBER_ID_REPLY: u16 = 502;
pub const OP_GET_VIBER_ID_REPLY: u16 = 504;
pub const OP_CHECK_EMAIL_STATUS_REPLY: u16 = 506;
pub const OP_CHANGE_VIBER_ID_EMAIL_REPLY: u16 = 512;
pub const OP_VIBER_ID_CHANGED: u16 = 513;
pub const OP_SEND_ACTION_TO_BOT: u16 = 515;
pub const OP_SEND_ACTION_TO_BOT_REPLY: u16 = 516;
pub const OP_CREATE_GROUP2_INVITE_REPLY: u16 = 520;
pub const OP_REVOKE_GROUP2_INVITE_REPLY: u16 = 522;
pub const OP_CHECK_GROUP2_INVITE_REPLY: u16 = 524;
pub const OP_GET_GROUP2_ACCESS_TOKEN_REPLY: u16 = 526;
pub const OP_GET_DOWNLOAD_DETAILS: u16 = 528;
pub const OP_GET_DOWNLOAD_DETAILS_REPLY: u16 = 529;
pub const OP_UPDATE_COMMUNITY_SETTINGS_REPLY: u16 = 531;
pub const OP_GDPR_COMMAND_REPLY: u16 = 533;
pub const OP_UPDATE_COMMUNITY_PRIVILEGES_REPLY: u16 = 535;
pub const OP_GET_ENCRYPTED_MIDS_REPLY: u16 = 537;
pub const OP_GET_USER_DOB_REPLY: u16 = 541;
pub const OP_GET_AD_INFO_REPLY: u16 = 543;
pub const OP_BILLING_TOKEN_BY_MID_REPLY: u16 = 545;
pub const OP_GROUP_BAN_USER_REPLY: u16 = 547;
pub const OP_SEND_INTERNAL_MSG_REPLY: u16 = 710;
pub const OP_RECV_INTERNAL_MSG: u16 = 711;
pub const OP_RECV_INTERNAL_MSG_ACK: u16 = 712;
pub const OP_UPDATE_MY_COMMUNITY_SETTINGS_REPLY: u16 = 715;
pub const OP_CHECK_ALLOWS_M2M_CHAT_REPLY: u16 = 717;
pub const OP_GET_COMMON_COMMUNITIES_REPLY: u16 = 719;
pub const OP_GET_MY_COMMUNITY_SETTINGS_REPLY: u16 = 721;
pub const OP_SECURE_SECONDARY_REGISTRATION_FAILURE: u16 = 722;
pub const OP_MESSAGE_RECEIVED_REPLYABLE_ACK_REPLY: u16 = 725;
pub const OP_GET_INVITE_LINKS_REPLY: u16 = 727;
pub const OP_GET_PERSONAL_DETAILS: u16 = 728;
pub const OP_GET_PERSONAL_DETAILS_REPLY: u16 = 729;
pub const OP_UPDATE_MUTE_GROUPS: u16 = 734;
pub const OP_UPDATE_MUTE_GROUPS_REPLY: u16 = 735;
pub const OP_GET_SETTINGS_REPLY: u16 = 737;
pub const OP_GET_MORE_USERS_INFO_REPLY: u16 = 739;
pub const OP_SEND_STATS_ACTION_REPLY: u16 = 743;
pub const OP_GET_SCHEDULED_MESSAGES_REPLY: u16 = 816;
pub const OP_SCHEDULED_MESSAGES_UPDATED: u16 = 817;
pub const OP_RESET_PIN_CODE_REPLY: u16 = 819;
pub const OP_CHANGE_G2_TYPE_REPLY: u16 = 825;
pub const OP_GET_BLOCK_LIST: u16 = 826;
pub const OP_GET_BLOCK_LIST_REPLY: u16 = 827;
pub const OP_CHANGE_G2_SETTINGS_REPLY: u16 = 831;
pub const OP_CONVERT_EMIDS: u16 = 832;
pub const OP_CONVERT_EMIDS_REPLY: u16 = 833;
pub const OP_CLIENT_TOKEN_REQUEST: u16 = 834;
pub const OP_CLIENT_TOKEN_REPLY: u16 = 835;
pub const OP_GET_G2_SERVICE_AUTH_TOKEN_REPLY: u16 = 837;
pub const OP_CHANGE_G2_MESSAGE_SETTINGS_REPLY: u16 = 839;
pub const OP_CHANGE_USER_PG_SETTINGS_REPLY: u16 = 842;
pub const OP_GET_USER_PG_SETTINGS_REPLY: u16 = 844;
pub const OP_REQUEST_SEND_AGAIN_REPLY: u16 = 846;
pub const OP_SEND_AGAIN_MESSAGES: u16 = 847;
pub const OP_SEND_AGAIN_MESSAGES_ACK: u16 = 848;
pub const OP_REPORT_RAKUTEN_CONNECT_REPLY: u16 = 852;
pub const OP_NTC_UPDATE_REPLY: u16 = 853;
pub const OP_UPDATE_VIBER_PLUS_SETTINGS_REPLY: u16 = 857;

/// Desktop platform constants verified in `sub_14022E190` & `sub_141146DC0`.
pub const SYSTEM_TYPE_WINDOWS_DESKTOP: u16 = 4;
pub const SYSTEM_TYPE_MACOS_DESKTOP: u16 = 5;
pub const SYSTEM_TYPE_LINUX_DESKTOP: u16 = 6;
pub const DEFAULT_LOGIN_FLAGS: u8 = 7;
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
    encode_keep_alive_with_pg_token(0)
}

/// `CKeepAliveMsg` (opcode 6, 45 bytes) carrying the persisted Public Group high-water mark
/// (`sub_14132E9D0`) at offset 10 so the server stops re-pushing `OP 217` (`CUpdatePublicGroupsMsg`).
pub fn encode_keep_alive_with_pg_token(last_pg_token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    // `sub_1411655B0` (18 bytes)
    w.write_u8(1); // network/active state
    w.write_u8(0);
    w.write_u64(now_unix_secs()); // timestamp in seconds
    w.write_u64(last_pg_token); // offset 10: last PG/channel token (`sub_14132E9D0`)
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
    encode_secure_login_with_pg_token(cid, udid, system_type, 0)
}

pub fn encode_secure_login_with_pg_token(
    cid: u32,
    udid: &[u8; 20],
    system_type: u16,
    last_pg_token: u64,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u32(cid);
    w.write_raw(udid);
    w.write_u8(7); // flags = 3 | 4 (desktop foreground + E2EE, `0x141149c2a..0x141149c44`)
    w.write_u32(0); // reconnect_counter
    w.write_raw(&[0u8; 32]); // reconnect_mac
    w.write_u16(PROTOCOL_VERSION); // offset 61: protocol_ver = 51
    w.write_u64(last_pg_token); // offset 63: last_pg_token (`sub_14132E9D0`)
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
    encode_login_response_with_pg_token(
        udid,
        system_type,
        mac,
        e2ee_identity_pub,
        e2ee_prekey_pair,
        0,
    )
}

/// `CLoginResponseMsg` (opcode 91) carrying the persisted `last_pg_token` (`sub_14132E9D0` ->
/// `[rbp+0x178]` at `0x1411524f7`) and desktop foreground flags (`7 = 1 | 2 | 4` at `0x141152561..0x14115258e`).
pub fn encode_login_response_with_pg_token(
    udid: &[u8; 20],
    system_type: u16,
    mac: &[u8; 32],
    e2ee_identity_pub: &[u8; 32],
    e2ee_prekey_pair: &[u8; 64],
    last_pg_token: u64,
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
    w.write_u8(DEFAULT_LOGIN_FLAGS); // 7 = 1 | 2 | 4 (foreground + desktop secondary + E2EE)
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
    w.write_u64(last_pg_token); // last_received_message_token (`sub_14116F770` +0x138, `sub_14132E9D0`)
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
    pub service_name: String,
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
        let service_name = r.read_string_or_default();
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
            service_name,
        })
    }
}

/// `CGroupMessageReceivedMsg` (opcode 101, verified 1:1 against `0x1411b0060` + `0x141313150`).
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
    pub seq_in_pg: u32,
    pub chat_type: u16,
    pub group_type: u8,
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
        let thumbnail = r.read_bytes_u16_or_default();
        let duration = r.read_u32_or_default();
        let _upload_dur = r.read_u32_or_default();
        let msg_info = r.read_string_or_default();
        let seq_in_pg = r.read_u32_or_default();
        let chat_type = r.read_u16_or_default();
        let _timebomb = r.read_u32_or_default();
        let group_type = r.read_u8_or_default();
        let _group2_access_token = r.read_string_or_default();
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
            seq_in_pg,
            chat_type,
            group_type,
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

/// `CGroupMessageLike` (opcode 337 / `0x151`, verified in `Viber.exe` `sub_14135C940` / `sub_1411B7099`).
/// Wire layout has NO UDID prefix: `GroupID(u64), LikeToken(u64), MessageToken(u64),
/// LikeSenderPhoneNumber(String), Flags(u32), Action(u8), TimeSent(u64), [ActionType(u32),
/// Reaction(u32), PrevReaction(u32), EmojiReaction(String), PrevEmojiReaction(String)]`.
#[derive(Debug, Clone)]
pub struct GroupMessageLikeMsg {
    pub group_id: u64,
    pub like_token: u64,
    pub message_token: u64,
    pub sender_mid: String,
    pub flags: u32,
    pub action: u8, // 0 = unlike, 1 = like
    pub time_sent_ms: u64,
    pub action_type: u32,
    pub reaction: u32,
    pub prev_reaction: u32,
    pub emoji: String,
    pub prev_emoji: String,
}

impl GroupMessageLikeMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let group_id = r.read_u64()?;
        let like_token = r.read_u64()?;
        let message_token = r.read_u64()?;
        let sender_mid = r.read_string_or_default();
        let flags = r.read_u32_or_default();
        let action = r.read_u8_or_default();
        let time_sent_ms = normalize_viber_ts_ms(r.read_u64_or_default());
        let action_type = r.read_u32_or_default();
        let reaction = r.read_u32_or_default();
        let prev_reaction = r.read_u32_or_default();
        let emoji = r.read_string_or_default();
        let prev_emoji = r.read_string_or_default();
        Ok(Self {
            group_id,
            like_token,
            message_token,
            sender_mid,
            flags,
            action,
            time_sent_ms,
            action_type,
            reaction,
            prev_reaction,
            emoji,
            prev_emoji,
        })
    }
}

/// `CGroupMessageLikeAck` (opcode 338 / `0x152`, `sub_1411B7280`): `LikeToken(u64)`.
pub fn encode_group_message_like_ack(like_token: u64) -> Vec<u8> {
    like_token.to_le_bytes().to_vec()
}

/// `CLikeGroupMessage` (opcode 335 / `0x14F`, verified 1:1 against `0x1411b73b0` -> `0x1412a0740` ->
/// `0x1413027d0` -> `0x14130d0f0`): send or remove a reaction/like on a message.
pub fn encode_like_group_message(
    udid: &[u8; 20],
    message_sender_phone: &str,
    group_id: u64,
    message_token: u64,
    seq: u32,
    action: u8, // 1 = add reaction, 0 = remove reaction
    action_type: u32,
    reaction: u32,
    emoji: &str,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string(message_sender_phone);
    w.write_u64(message_token);
    w.write_u64(group_id);
    w.write_u32(seq);
    w.write_u8(action);
    w.write_u64(now_unix_millis()); // TimeSent
    w.write_u64(0); // ClientMediaType
    w.write_string(""); // MediaTypeExtraData
    w.write_u32(action_type);
    w.write_u32(reaction);
    w.write_u32(0); // PrevReaction
    w.write_string(emoji);
    w.write_string(""); // PrevEmojiReaction
    w.into_bytes()
}

/// `CMessageDeliveredMsg` (opcode 85, verified against `0x1411b5610`).
#[derive(Debug, Clone)]
pub struct MessageDeliveredMsg {
    pub from_udid: [u8; 20],
    pub message_token: u64,
    pub time_delivered: u64,
    pub message_seq: u32,
    pub flags: u32,
    pub from_number: String,
    pub seq_in_pg: u32,
}

impl MessageDeliveredMsg {
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        Ok(Self {
            from_udid: r.read_fixed::<20>()?,
            message_token: r.read_u64()?,
            time_delivered: normalize_viber_ts_ms(r.read_u64_or_default()),
            message_seq: r.read_u32_or_default(),
            flags: r.read_u32_or_default(),
            from_number: r.read_string_or_default(),
            seq_in_pg: r.read_u32_or_default(),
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
            time_sent: normalize_viber_ts_ms(r.read_u64_or_default()),
            is_dm: r.read_i8_or_default(),
        })
    }
}

/// `CGetPublicGroupInfoReplyMsg` (opcode 227, `sub_1411C83A0` -> `sub_1412BA090`).
#[derive(Debug, Clone)]
pub struct PublicGroupInfoReplyMsg {
    pub group_id: u64,
    pub group_type: u8,
    pub status: u8,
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
        let status = r.read_u8_or_default();
        let seq = r.read_u32_or_default();
        let _flags = r.read_u8_or_default();
        // GroupAttributes: GroupName, GroupUri, IconDownloadID, ...
        let group_name = r.read_string_or_default();
        let _uri = r.read_string_or_default();
        let icon_download_id = r.read_string_or_default();
        Ok(Self {
            group_id,
            group_type,
            status,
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

pub fn encode_get_app_details(udid: &[u8; 20], app_ids: &[u32], seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u16(app_ids.len().min(u16::MAX as usize) as u16);
    for &id in app_ids.iter().take(u16::MAX as usize) {
        w.write_u32(id);
    }
    w.write_u32(seq);
    w.into_bytes()
}

#[derive(Debug, Clone)]
pub struct AppDetailEntry {
    pub app_id: u32,
    pub app_type: u8,
    pub name: String,
    pub client_data: String,
    pub platform_data: String,
    pub status: u32,
    pub replyable: bool,
}

#[derive(Debug, Clone)]
pub struct GetAppDetailsReplyMsg {
    pub apps: Vec<AppDetailEntry>,
    pub status: u32,
    pub seq: u32,
}

impl GetAppDetailsReplyMsg {
    /// Decodes `CGetAppDetailsReplyMsg` (opcode 399, `0x1411cce40` + `0x1412a0320` + `0x1412a00f0`).
    /// Wire layout per element verified against live SN response:
    /// `AppID(u32), type(u16), Name(String), ClientData(String), dummy(u8),
    ///  PlatformData(String), dummy2(String), Status(u32), Replyable(u8), dummy3(u8)`.
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let count = r.read_u16_or_default() as usize;
        let mut apps = Vec::with_capacity(count.min(512));
        for _ in 0..count.min(512) {
            if r.remaining() < 6 {
                break;
            }
            let entry = Self::decode_entry(&mut r);
            if entry.app_id > 0 {
                apps.push(entry);
            }
        }
        let status = r.read_u32_or_default();
        let seq = r.read_u32_or_default();
        Ok(Self { apps, status, seq })
    }

    fn decode_entry(er: &mut Reader<'_>) -> AppDetailEntry {
        let app_id = er.read_u32_or_default();
        let app_type = er.read_u16_or_default() as u8;
        let name = er.read_string_or_default();
        let client_data = er.read_string_or_default();
        let _dummy = er.read_u8_or_default();
        let platform_data = er.read_string_or_default();
        let _dummy2 = er.read_string_or_default();
        let status = er.read_u32_or_default();
        let replyable = er.read_u8_or_default() != 0;
        let _dummy3 = er.read_u8_or_default();
        AppDetailEntry {
            app_id,
            app_type,
            name,
            client_data,
            platform_data,
            status,
            replyable,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PublicGroupUpdateItem {
    pub group_id: u64,
    pub last_media_type: u8,
    pub last_msg_text: String,
    pub sender_encrypted_phone: String,
    pub last_msg_token: u64,
    pub timestamp_ms: i64,
}

#[derive(Debug, Clone)]
pub struct UpdatePublicGroupsMsg {
    pub most_recent_token: u64,
    pub groups: Vec<PublicGroupUpdateItem>,
}

impl UpdatePublicGroupsMsg {
    /// Decodes `CUpdatePublicGroupsMsg` (opcode 217, verified 1:1 against `0x1411d4ca0` + `0x141271280`).
    /// Wire fields per entry are `GroupID, Revision, NumWatchers, LastMsgID, LastMediaType,
    /// LastMsgText, SenderEncryptedPhone` (+ `LastTokenOfMsgs, LastTimestampOfMsgs` for UpdatedGroups/Group2Info,
    /// plus `GroupRole(u16), UserSubscribeState(u8), Group2AccessToken(String), MoreInfo(Map<u32,String>)` for Group2Info).
    pub fn decode(body: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(body);
        let _udid = r.read_fixed::<20>()?;
        let mut groups = Vec::new();

        // 1. Filler: ArrayU16<PublicGroupUpdate>
        let filler_count = r.read_u16_or_default() as usize;
        for _ in 0..filler_count.min(2048) {
            if r.is_eof() {
                break;
            }
            let group_id = r.read_u64_or_default();
            let _revision = r.read_u32_or_default();
            let _num_watchers = r.read_u32_or_default();
            let _last_msg_id = r.read_u32_or_default();
            let last_media_type = r.read_u8_or_default();
            let last_msg_text = r.read_string_or_default();
            let sender_encrypted_phone = r.read_string_or_default();
            if group_id > 0 {
                groups.push(PublicGroupUpdateItem {
                    group_id,
                    last_media_type,
                    last_msg_text,
                    sender_encrypted_phone,
                    last_msg_token: 0,
                    timestamp_ms: 0,
                });
            }
        }

        // 2. UpdatedGroups: ArrayU16<UpdatedPublicGroup>
        if !r.is_eof() {
            let ug_count = r.read_u16_or_default() as usize;
            for _ in 0..ug_count.min(2048) {
                if r.is_eof() {
                    break;
                }
                let group_id = r.read_u64_or_default();
                let _revision = r.read_u32_or_default();
                let _num_watchers = r.read_u32_or_default();
                let _last_msg_id = r.read_u32_or_default();
                let last_media_type = r.read_u8_or_default();
                let last_msg_text = r.read_string_or_default();
                let sender_encrypted_phone = r.read_string_or_default();
                let last_msg_token = r.read_u64_or_default();
                let ts_raw = r.read_u64_or_default();
                if group_id > 0 {
                    groups.push(PublicGroupUpdateItem {
                        group_id,
                        last_media_type,
                        last_msg_text,
                        sender_encrypted_phone,
                        last_msg_token,
                        timestamp_ms: normalize_viber_ts_ms(ts_raw) as i64,
                    });
                }
            }
        }

        // 3. MostRecentToken: u64
        let most_recent_token = if !r.is_eof() { r.read_u64_or_default() } else { 0 };

        // 4. PgRoles: ArrayU16<(GroupRole: u16, UserSubscribeState: u8)>
        if !r.is_eof() {
            let ef_count = r.read_u16_or_default() as usize;
            for _ in 0..ef_count.min(4096) {
                if r.remaining() < 3 {
                    break;
                }
                let _role = r.read_u16_or_default();
                let _sub_state = r.read_u8_or_default();
            }
        }

        // 5. Group2Info: ArrayU16<UpdatedPublicGroup + GroupRole(u16) + UserSubscribeState(u8) +
        //    Group2AccessToken(String) + MoreInfo(Map<u32, String>)>
        if !r.is_eof() {
            let g2_count = r.read_u16_or_default() as usize;
            for _ in 0..g2_count.min(2048) {
                if r.is_eof() {
                    break;
                }
                let group_id = r.read_u64_or_default();
                let _revision = r.read_u32_or_default();
                let _num_watchers = r.read_u32_or_default();
                let _last_msg_id = r.read_u32_or_default();
                let last_media_type = r.read_u8_or_default();
                let last_msg_text = r.read_string_or_default();
                let sender_encrypted_phone = r.read_string_or_default();
                let last_msg_token = r.read_u64_or_default();
                let ts_raw = r.read_u64_or_default();
                let _group_role = r.read_u16_or_default();
                let _user_subscribe_state = r.read_u8_or_default();
                let _group2_access_token = r.read_string_or_default();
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
                        last_media_type,
                        last_msg_text,
                        sender_encrypted_phone,
                        last_msg_token,
                        timestamp_ms: normalize_viber_ts_ms(ts_raw) as i64,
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

/// `CDeletedMessageMsg` (opcode 362 / `0x16a`, verified in `Viber.exe` `sub_1411E1030`):
/// `UDID[20] + PeerNumber(String) + GroupID(u64) + MessageToken(u64) + [TimeSent(u64), isSilent(u8)]`.
#[derive(Debug, Clone)]
pub struct DeletedMessageMsg {
    pub udid: [u8; 20],
    pub peer_number: String,
    pub group_id: u64,
    pub message_token: u64,
    pub time_sent: u64,
    pub is_silent: bool,
}

impl DeletedMessageMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let peer_number = r.read_string_or_default();
        let group_id = r.read_u64_or_default();
        let message_token = r.read_u64()?;
        let time_sent = normalize_viber_ts_ms(r.read_u64_or_default());
        let is_silent = r.read_u8_or_default() != 0;
        Ok(Self {
            udid,
            peer_number,
            group_id,
            message_token,
            time_sent,
            is_silent,
        })
    }
}

/// `CDeletedMessageAckMsg` (opcode 363 / `0x16b`, `sub_1411C5EB0`): `UDID[20] + MessageToken(u64)`.
pub fn encode_deleted_message_ack(udid: &[u8; 20], message_token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(message_token);
    w.into_bytes()
}

/// `CConversationSynchedMsg` (opcode 166, `sub_14130B430`) — incoming read-receipt sync.
#[derive(Debug, Clone)]
pub struct ConversationSynchedMsg {
    pub udid: [u8; 20],
    pub peer_number: String,
    pub last_message_token: u64,
    pub flags: u32,
}

impl ConversationSynchedMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let peer_number = r.read_string_or_default();
        let last_message_token = r.read_u64_or_default();
        let flags = r.read_u32_or_default();
        Ok(Self {
            udid,
            peer_number,
            last_message_token,
            flags,
        })
    }
}

/// `CConversationSynchedAckMsg` (opcode 165, `sub_1411C99F0` + `sub_14130B430`):
/// `UDID[20] + PeerNumber(String) + LastMessageToken(u64) + Flags(u32)`.
pub fn encode_conversation_synched_ack(
    udid: &[u8; 20],
    peer_number: &str,
    last_message_token: u64,
    flags: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_string(peer_number);
    w.write_u64(last_message_token);
    w.write_u32(flags);
    w.into_bytes()
}

/// `CGroupSynchedAckMsg` (opcode 131, `sub_1411C8D20`):
/// `UDID[20] + GroupID(u64) + LastMessageToken(u64) + Flags(u32)`.
pub fn encode_group_synched_ack(
    udid: &[u8; 20],
    group_id: u64,
    last_message_token: u64,
    flags: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(group_id);
    w.write_u64(last_message_token);
    w.write_u32(flags);
    w.into_bytes()
}

// =========================================================================
// Additional Non-Call Server->Client Protocol Opcodes & Exact ACKs
// =========================================================================

/// `CWebNotificationMsg` (opcode 259, `sub_1411E0E10`).
#[derive(Debug, Clone)]
pub struct WebNotificationMsg {
    pub udid: [u8; 20],
    pub token: u64,
    pub notification: String,
    pub notification_type: u32,
    pub push_op: String,
    pub push_msg_info: String,
}

impl WebNotificationMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let token = r.read_u64()?;
        let notification = r.read_string_or_default();
        let notification_type = r.read_u32_or_default();
        let push_op = r.read_string_or_default();
        let push_msg_info = r.read_string_or_default();
        Ok(Self {
            udid,
            token,
            notification,
            notification_type,
            push_op,
            push_msg_info,
        })
    }
}

/// `CWebNotificationAckMsg` (opcode 260, `sub_1411B59F0`): `UDID[20] + Token(u64)`.
pub fn encode_web_notification_ack(udid: &[u8; 20], token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(token);
    w.into_bytes()
}

/// `CUpdateUnsavedContactDetailsMsg` (opcode 265, `sub_1412AD080` / `sub_1411CC2E0`).
/// Wire layout: `UDID[20], Token(u64), PhoneNumber, DownloadID, ClientName, Flags(u8), NewPhoneNumber`.
#[derive(Debug, Clone)]
pub struct UpdateUnsavedContactDetailsMsg {
    pub udid: [u8; 20],
    pub token: u64,
    pub phone_number: String,
    pub download_id: String,
    pub client_name: String,
    pub flags: u8,
    pub new_phone_number: String,
}

impl UpdateUnsavedContactDetailsMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let token = r.read_u64()?;
        let phone_number = r.read_string_or_default();
        let download_id = r.read_string_or_default();
        let client_name = r.read_string_or_default();
        let flags = r.read_u8_or_default();
        let new_phone_number = r.read_string_or_default();
        Ok(Self {
            udid,
            token,
            phone_number,
            download_id,
            client_name,
            flags,
            new_phone_number,
        })
    }
}

/// `CUpdateUnsavedContactDetailsAckMsg` (opcode 266, `sub_1411CC530`): `UDID[20] + Token(u64)`.
pub fn encode_update_unsaved_contact_details_ack(udid: &[u8; 20], token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(token);
    w.into_bytes()
}

/// Entry inside `CSyncPeerTrustTimestampRecvMsg` (opcode 382, `sub_14116B1F0`).
#[derive(Debug, Clone)]
pub struct PeerTrustEntry {
    pub peer: String,
    pub trusted: bool,
    pub key_hash: [u8; 32],
    pub timestamp: u64,
}

/// `CSyncPeerTrustTimestampRecvMsg` (opcode 382, `sub_1413497F0` + `sub_141164C30`).
#[derive(Debug, Clone)]
pub struct SyncPeerTrustTimestampRecvMsg {
    pub entries: Vec<PeerTrustEntry>,
    pub token: u64,
}

impl SyncPeerTrustTimestampRecvMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let count = r.read_u32()? as usize;
        if count > 0x10_000 {
            return Err(CodecError::UnexpectedEof(count));
        }
        let mut entries = Vec::with_capacity(count.min(256));
        for _ in 0..count {
            let peer = r.read_string()?;
            let trusted = r.read_u8()? != 0;
            let key_hash = r.read_fixed::<32>()?;
            let timestamp = r.read_u64()?;
            entries.push(PeerTrustEntry {
                peer,
                trusted,
                key_hash,
                timestamp,
            });
        }
        let token = r.read_u64()?;
        Ok(Self { entries, token })
    }
}

/// ACK for `CSyncPeerTrustTimestampRecvMsg` (opcode 347, `sub_14112F790`): `Token(u64)`.
pub fn encode_sync_peer_trust_timestamp_ack(token: u64) -> Vec<u8> {
    token.to_le_bytes().to_vec()
}

/// `CUpdateSelfUserDetailsMsg` (opcode 161, verified 1:1 against `0x1411cc6f0`).
/// Wire layout: `UDID[20], Token(u64), DownloadID(String), Name(String), Flags(u8)`.
#[derive(Debug, Clone)]
pub struct UpdateSelfUserDetailsMsg {
    pub udid: [u8; 20],
    pub token: u64,
    pub download_id: String,
    pub display_name: String,
    pub flags: u8,
}

impl UpdateSelfUserDetailsMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let token = r.read_u64()?;
        let download_id = r.read_string_or_default();
        let display_name = r.read_string_or_default();
        let flags = r.read_u8_or_default();
        Ok(Self {
            udid,
            token,
            download_id,
            display_name,
            flags,
        })
    }
}

/// `CUpdateSelfUserDetailsAckMsg` (opcode 162, `sub_1411CC840`): `UDID[20] + Token(u64)`.
pub fn encode_update_self_user_details_ack(udid: &[u8; 20], token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(token);
    w.into_bytes()
}

/// `CMessagesSynchedMsg` (opcode 137, verified 1:1 against `0x1411c92d0`):
/// `UDID[20] + ReadConversationTokens(ArrayU16<(Token: u64, PeerNum: String)>) +
///  DeletedConversationTokens(ArrayU16<(Token: u64, PeerNum: String)>) +
///  ReadGroupTokens(ArrayU16<(Token: u64, GroupID: u64)>) +
///  DeletedGroupTokens(ArrayU16<(Token: u64, GroupID: u64)>)`.
#[derive(Debug, Clone)]
pub struct MessagesSynchedMsg {
    pub udid: [u8; 20],
    pub read_tokens: Vec<(String, u64)>,
    pub deleted_tokens: Vec<(String, u64)>,
    pub read_group_tokens: Vec<(u64, u64)>,
    pub deleted_group_tokens: Vec<(u64, u64)>,
}

impl MessagesSynchedMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let read_count = r.read_u16_or_default() as usize;
        let mut read_tokens = Vec::with_capacity(read_count.min(256));
        for _ in 0..read_count.min(1024) {
            if r.is_eof() {
                break;
            }
            let tok = r.read_u64_or_default();
            let peer = r.read_string_or_default();
            if tok > 0 {
                read_tokens.push((peer, tok));
            }
        }
        let del_count = r.read_u16_or_default() as usize;
        let mut deleted_tokens = Vec::with_capacity(del_count.min(256));
        for _ in 0..del_count.min(1024) {
            if r.is_eof() {
                break;
            }
            let tok = r.read_u64_or_default();
            let peer = r.read_string_or_default();
            if tok > 0 {
                deleted_tokens.push((peer, tok));
            }
        }
        let rgrp_count = r.read_u16_or_default() as usize;
        let mut read_group_tokens = Vec::with_capacity(rgrp_count.min(256));
        for _ in 0..rgrp_count.min(1024) {
            if r.is_eof() {
                break;
            }
            let tok = r.read_u64_or_default();
            let gid = r.read_u64_or_default();
            if tok > 0 {
                read_group_tokens.push((gid, tok));
            }
        }
        let dgrp_count = r.read_u16_or_default() as usize;
        let mut deleted_group_tokens = Vec::with_capacity(dgrp_count.min(256));
        for _ in 0..dgrp_count.min(1024) {
            if r.is_eof() {
                break;
            }
            let tok = r.read_u64_or_default();
            let gid = r.read_u64_or_default();
            if tok > 0 {
                deleted_group_tokens.push((gid, tok));
            }
        }
        Ok(Self {
            udid,
            read_tokens,
            deleted_tokens,
            read_group_tokens,
            deleted_group_tokens,
        })
    }
}

/// `CMessagesSynchedAckMsg` (opcode 128, `sub_1411C9580`):
/// `UDID[20] + AckedReadTokens(u16 len + u64[]) + AckedDeletedTokens(u16 len + u64[])`.
pub fn encode_messages_synched_ack(
    udid: &[u8; 20],
    read_tokens: &[u64],
    deleted_tokens: &[u64],
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64_array_u16(read_tokens);
    w.write_u64_array_u16(deleted_tokens);
    w.into_bytes()
}

/// `CSyncActionOnPGMsg` (opcode 213, verified 1:1 against `0x1411c8f50`):
/// `UDID[20], GroupID(u64), MessageToken(u64), SeqInPG(u32), ClientAction(u8), ActionToken(u64),
///  [Reaction(u32), PrevReaction(u32), EmojiReaction(String), PrevEmojiReaction(String)]`.
#[derive(Debug, Clone)]
pub struct SyncActionOnPgMsg {
    pub udid: [u8; 20],
    pub group_id: u64,
    pub message_token: u64,
    pub seq_in_pg: u32,
    pub client_action: u8,
    pub action_token: u64,
    pub reaction: u32,
    pub emoji: String,
}

impl SyncActionOnPgMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let message_token = r.read_u64()?;
        let seq_in_pg = r.read_u32_or_default();
        let client_action = r.read_u8_or_default();
        let action_token = r.read_u64_or_default();
        let reaction = r.read_u32_or_default();
        let _prev_reaction = r.read_u32_or_default();
        let emoji = r.read_string_or_default();
        let _prev_emoji = r.read_string_or_default();
        Ok(Self {
            udid,
            group_id,
            message_token,
            seq_in_pg,
            client_action,
            action_token,
            reaction,
            emoji,
        })
    }
}

/// `CSyncActionOnPGAckMsg` (opcode 214, `sub_1411C9110`): `UDID[20] + ActionToken(u64)`.
pub fn encode_sync_action_on_pg_ack(udid: &[u8; 20], action_token: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(action_token);
    w.into_bytes()
}

/// `CPGMessageReceivedMsg` (opcode 222, verified 1:1 against `0x1411b0250` + `0x141314cb0`):
/// `ToUDID[20], GroupID(u64), GroupName, MessageToken(u64), SeqInPG(u32), Revision(u32),
///  EncryptedPhoneNumber, ClientName, Text, TimeSent(u64), Flags(u32), lon(i32), lat(i32),
///  mediaType(u8), BucketName, DownloadID, Thumbnail(BytesU16), Duration(u32), UploadDuration(u32),
///  [MsgInfo, GroupType(u8), Group2AccessToken, SenderDownloadID, SenderName, ...]`.
#[derive(Debug, Clone)]
pub struct PgMessageReceivedMsg {
    pub base: GroupMessageReceivedMsg,
    pub revision: u32,
    pub sender_download_id: String,
    pub sender_name: String,
}

impl PgMessageReceivedMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let to_udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let group_name = r.read_string_or_default();
        let message_token = r.read_u64()?;
        let seq_in_pg = r.read_u32_or_default();
        let revision = r.read_u32_or_default();
        let origin_phone_number = r.read_string_or_default();
        let client_name = r.read_string_or_default();
        let text = r.read_string_or_default();
        let time_sent = normalize_viber_ts_ms(r.read_u64_or_default());
        let flags = r.read_u32_or_default();
        let lon = r.read_i32_or_default();
        let lat = r.read_i32_or_default();
        let media_type = r.read_u8_or_default();
        let bucket_name = r.read_string_or_default();
        let download_id = r.read_string_or_default();
        let thumbnail = r.read_bytes_u16_or_default();
        let duration = r.read_u32_or_default();
        let _upload_dur = r.read_u32_or_default();
        let msg_info = r.read_string_or_default();
        let group_type = r.read_u8_or_default();
        let _group2_access_token = r.read_string_or_default();
        let sender_download_id = r.read_string_or_default();
        let sender_name = r.read_string_or_default();
        let effective_sender = if !sender_name.is_empty() {
            sender_name
        } else {
            client_name.clone()
        };
        Ok(Self {
            sender_download_id,
            sender_name: effective_sender,
            revision,
            base: GroupMessageReceivedMsg {
                to_udid,
                group_id,
                group_name,
                message_token,
                origin_phone_number,
                text,
                time_sent,
                flags,
                message_seq: seq_in_pg,
                client_name,
                server_time: time_sent,
                lon,
                lat,
                media_type,
                bucket_name,
                download_id,
                thumbnail,
                duration,
                msg_info,
                seq_in_pg,
                chat_type: 0,
                group_type,
            },
        })
    }
}

/// `CPGChangeReceivedMsg` (opcode 223, verified 1:1 against `0x1411b0380` + `0x141316290`):
/// `ToUDID[20], GroupID(u64), GroupName, ClientName, EncryptedPhone, Timesent(u64), Revision(u32),
///  Token(u64), SeqInPG(u32), Flags(u16), MsgType(u8), Members(ArrayU16<(String,String,String,u32)>),
///  Attributes(GroupAttributes), NumWatchers(u32), ...`.
#[derive(Debug, Clone)]
pub struct PgChangeReceivedMsg {
    pub to_udid: [u8; 20],
    pub group_id: u64,
    pub group_name: String,
    pub icon_download_id: String,
    pub time_sent_ms: u64,
    pub revision: u32,
    pub token: u64,
    pub seq_in_pg: u32,
    pub flags: u16,
    pub msg_type: u8,
    pub num_watchers: u32,
}

impl PgChangeReceivedMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let to_udid = r.read_fixed::<20>()?;
        let group_id = r.read_u64()?;
        let mut group_name = r.read_string_or_default();
        let _client_name = r.read_string_or_default();
        let _encrypted_phone = r.read_string_or_default();
        let time_sent_ms = normalize_viber_ts_ms(r.read_u64_or_default());
        let revision = r.read_u32_or_default();
        let token = r.read_u64_or_default();
        let seq_in_pg = r.read_u32_or_default();
        let flags = r.read_u16_or_default();
        let msg_type = r.read_u8_or_default();

        // Members: ArrayU16<(PhoneNumber, ClientName, DownloadID, Role: u32)>
        let mcount = r.read_u16_or_default() as usize;
        for _ in 0..mcount.min(4096) {
            if r.is_eof() {
                break;
            }
            let _phone = r.read_string_or_default();
            let _name = r.read_string_or_default();
            let _dlid = r.read_string_or_default();
            let _role = r.read_u32_or_default();
        }

        // Attributes: GroupAttributes (0x14128f7e0)
        let mut icon_download_id = String::new();
        let mut num_watchers = 0u32;
        if !r.is_eof() {
            let attr_name = r.read_string_or_default();
            if !attr_name.is_empty() {
                group_name = attr_name;
            }
            let _uri = r.read_string_or_default();
            icon_download_id = r.read_string_or_default();
            let _bg = r.read_string_or_default();
            let _tagline = r.read_string_or_default();
            let tcount = r.read_u16_or_default() as usize;
            for _ in 0..tcount.min(256) {
                if r.is_eof() {
                    break;
                }
                let _ = r.read_string_or_default();
            }
            let _lon = r.read_i32_or_default();
            let _lat = r.read_i32_or_default();
            let _country = r.read_string_or_default();
            let _gtype = r.read_u32_or_default();
            let _rev = r.read_u32_or_default();
            let _aflags = r.read_u16_or_default();
            num_watchers = r.read_u32_or_default();
        }

        Ok(Self {
            to_udid,
            group_id,
            group_name,
            icon_download_id,
            time_sent_ms,
            revision,
            token,
            seq_in_pg,
            flags,
            msg_type,
            num_watchers,
        })
    }
}

/// `CSendBannerToClientMsg` (opcode 369, `sub_1411B5BB0`).
#[derive(Debug, Clone)]
pub struct SendBannerToClientMsg {
    pub message_token: u64,
    pub banner_info: String,
    pub end_time: u64,
    pub tag: String,
}

impl SendBannerToClientMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let message_token = r.read_u64()?;
        let banner_info = r.read_string_or_default();
        let end_time = r.read_u64_or_default();
        let tag = r.read_string_or_default();
        Ok(Self {
            message_token,
            banner_info,
            end_time,
            tag,
        })
    }
}

/// `CSendBannerToClientAckMsg` (opcode 370, `sub_1411B5DF0`): `MessageToken(u64) + Status(u8)`.
pub fn encode_send_banner_to_client_ack(message_token: u64, status: u8) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(message_token);
    w.write_u8(status);
    w.into_bytes()
}

/// Entry inside `CAddressBookDeltaUpdateV2Msg` (opcode 423).
#[derive(Debug, Clone)]
pub struct AddressBookDeltaContact {
    pub phone_number: String,
    pub mid: String,
    pub client_name: String,
    pub download_id: String,
    pub deleted: bool,
}

/// `CAddressBookDeltaUpdateV2Msg` (opcode 423, verified 1:1 against `0x1411bc430` + `0x141271f90`):
/// `UDID[20], BaseRevision(u32), Revision(u32), NewPhones(ArrayU16<ABContactV2>),
///  ChangedPhones(ArrayU16<ABContactV2>), DeletedPhones(ArrayU16<String>), MessageToken(u64)`.
#[derive(Debug, Clone)]
pub struct AddressBookDeltaUpdateV2Msg {
    pub udid: [u8; 20],
    pub base_revision: u32,
    pub revision: u32,
    pub contacts: Vec<AddressBookDeltaContact>,
    pub message_token: u64,
}

impl AddressBookDeltaUpdateV2Msg {
    fn decode_contact_list(r: &mut Reader<'_>, out: &mut Vec<AddressBookDeltaContact>) {
        let count = r.read_u16_or_default() as usize;
        for _ in 0..count.min(4096) {
            if r.is_eof() {
                break;
            }
            let mid = r.read_string_or_default();
            let _vid = r.read_string_or_default();
            let phone = r.read_string_or_default();
            let name = r.read_string_or_default();
            let _sort_name = r.read_string_or_default();
            let dl_id = r.read_string_or_default();
            if r.remaining() >= 2 {
                let more_count = r.read_u16_or_default() as usize;
                for _ in 0..more_count.min(64) {
                    if r.is_eof() {
                        break;
                    }
                    let _k = r.read_u32_or_default();
                    let _v = r.read_string_or_default();
                }
            }
            let _flags = r.read_u32_or_default();
            if !phone.is_empty() || !mid.is_empty() {
                out.push(AddressBookDeltaContact {
                    phone_number: phone,
                    mid,
                    client_name: name,
                    download_id: dl_id,
                    deleted: false,
                });
            }
        }
    }

    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let udid = r.read_fixed::<20>()?;
        let base_revision = r.read_u32_or_default();
        let revision = r.read_u32_or_default();
        let mut contacts = Vec::new();
        Self::decode_contact_list(&mut r, &mut contacts); // NewPhones
        Self::decode_contact_list(&mut r, &mut contacts); // ChangedPhones
        let del_count = r.read_u16_or_default() as usize;
        for _ in 0..del_count.min(4096) {
            if r.is_eof() {
                break;
            }
            let phone = r.read_string_or_default();
            if !phone.is_empty() {
                contacts.push(AddressBookDeltaContact {
                    phone_number: phone,
                    mid: String::new(),
                    client_name: String::new(),
                    download_id: String::new(),
                    deleted: true,
                });
            }
        }
        let message_token = r.read_u64_or_default();
        Ok(Self {
            udid,
            base_revision,
            revision,
            contacts,
            message_token,
        })
    }
}

/// `CAddressBookDeltaUpdateAckMsg` (opcode 281, `sub_1411BC590`):
/// `UDID[20] + MessageToken(u64) + Flags(u16) + Revision(u32)`.
pub fn encode_address_book_delta_update_ack(
    udid: &[u8; 20],
    message_token: u64,
    flags: u16,
    revision: u32,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u64(message_token);
    w.write_u16(flags);
    w.write_u32(revision);
    w.into_bytes()
}

/// `CSecretChatReceivedEventMsg` (opcode 480, `sub_1411A8FF0`).
#[derive(Debug, Clone)]
pub struct SecretChatReceivedEventMsg {
    pub mid: String,
    pub group_id: u64,
    pub token: u64,
    pub event_type: u8,
    pub timebomb_sec: u32,
    pub flags: u32,
}

impl SecretChatReceivedEventMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let mid = r.read_string_or_default();
        let group_id = r.read_u64_or_default();
        let token = r.read_u64()?;
        let event_type = r.read_u8_or_default();
        let timebomb_sec = r.read_u32_or_default();
        let flags = r.read_u32_or_default();
        Ok(Self {
            mid,
            group_id,
            token,
            event_type,
            timebomb_sec,
            flags,
        })
    }
}

/// ACK for `CSecretChatReceivedEventMsg` (opcode 481, verified against `0x1411a71c0`): `Token(u64) + Flags(u16)`.
pub fn encode_secret_chat_received_event_ack(token: u64, flags: u16) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u64(token);
    w.write_u16(flags);
    w.into_bytes()
}

/// `CRecvInternalMsg` (opcode 711, `sub_1411D25C0`).
#[derive(Debug, Clone)]
pub struct RecvInternalMsg {
    pub token: u64,
    pub src_mid: String,
    pub src_cid: u32,
    pub data: String,
}

impl RecvInternalMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let token = r.read_u64()?;
        let src_mid = r.read_string_or_default();
        let src_cid = r.read_u32_or_default();
        let data = r.read_string_or_default();
        Ok(Self {
            token,
            src_mid,
            src_cid,
            data,
        })
    }
}

/// `CRecvInternalMsgAck` (opcode 712, `sub_1411D27E0`): `Token(u64)`.
pub fn encode_recv_internal_msg_ack(token: u64) -> Vec<u8> {
    token.to_le_bytes().to_vec()
}

/// `CSendAgainMessagesMsg` (opcode 847, `sub_1411DBBE0`).
#[derive(Debug, Clone)]
pub struct SendAgainMessagesMsg {
    pub mid: String,
    pub token: u64,
}

impl SendAgainMessagesMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let mid = r.read_string_or_default();
        let token = r.read_u64()?;
        Ok(Self { mid, token })
    }
}

/// `CSendAgainMessagesAckMsg` (opcode 848, `sub_1411DBDD0`): `Token(u64)`.
pub fn encode_send_again_messages_ack(token: u64) -> Vec<u8> {
    token.to_le_bytes().to_vec()
}

/// `CConvertEMIDsReplyMsg` (opcode 833, `sub_1411BBA10`).
#[derive(Debug, Clone)]
pub struct ConvertEmidsReplyMsg {
    pub seq: u32,
    pub status: u32,
    pub mappings: Vec<(String, String)>,
}

impl ConvertEmidsReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let seq = r.read_u32_or_default();
        let status = r.read_u32_or_default();
        let count = r.read_u16_or_default() as usize;
        let mut mappings = Vec::with_capacity(count.min(256));
        for _ in 0..count.min(1024) {
            if r.is_eof() {
                break;
            }
            let k = r.read_string_or_default();
            let v = r.read_string_or_default();
            if !k.is_empty() && !v.is_empty() {
                mappings.push((k, v));
            }
        }
        Ok(Self {
            seq,
            status,
            mappings,
        })
    }
}

/// `CSecondaryContactSharedMsg` (opcode 342).
#[derive(Debug, Clone)]
pub struct SecondaryContactSharedMsg {
    pub phone_number: String,
    pub mid: String,
    pub name: String,
    pub download_id: String,
}

impl SecondaryContactSharedMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let phone_number = r.read_string_or_default();
        let name = r.read_string_or_default();
        let mid = r.read_string_or_default();
        let download_id = r.read_string_or_default();
        Ok(Self {
            phone_number,
            mid,
            name,
            download_id,
        })
    }
}

/// `CUnregisteredNumberMsg` (opcode 59).
#[derive(Debug, Clone)]
pub struct UnregisteredNumberMsg {
    pub phone_number: String,
}

impl UnregisteredNumberMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let phone_number = r.read_string_or_default();
        Ok(Self { phone_number })
    }
}

/// `CGetBlockListReplyMsg` (opcode 827, verified 1:1 against `0x1411d8f10`):
/// `Seq(u32), Status(u8), BlockedUsers(ArrayU16<String>), ExtBlockedPhoneNums(ArrayU16<String>)`.
#[derive(Debug, Clone)]
pub struct GetBlockListReplyMsg {
    pub seq: u32,
    pub status: u8,
    pub blocked_numbers: Vec<String>,
}

impl GetBlockListReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let seq = r.read_u32_or_default();
        let status = r.read_u8_or_default();
        let count = r.read_u16_or_default() as usize;
        let mut blocked_numbers = Vec::with_capacity(count.min(256));
        for _ in 0..count.min(2048) {
            if r.is_eof() {
                break;
            }
            let num = r.read_string_or_default();
            if !num.is_empty() {
                blocked_numbers.push(num);
            }
        }
        if !r.is_eof() {
            let ext_count = r.read_u16_or_default() as usize;
            for _ in 0..ext_count.min(2048) {
                if r.is_eof() {
                    break;
                }
                let num = r.read_string_or_default();
                if !num.is_empty() {
                    blocked_numbers.push(num);
                }
            }
        }
        Ok(Self {
            seq,
            status,
            blocked_numbers,
        })
    }
}

/// Returns the official Viber protocol class name for any non-call server->client opcode
/// registered in `Viber.exe` 29.9.2 (`SimpleRTTI` + `IncomingMessageRouter`), or `None` for
/// unknown/call-only opcodes.
pub fn non_call_opcode_name(op: u16) -> Option<&'static str> {
    Some(match op {
        2 => "CLoginReplyMsg",
        5 => "CDisconnectNotification",
        7 => "CKeepAliveReplyMsg",
        10 => "CServerEvent",
        19 => "COnClickReplyMsg",
        28 => "CIsRegisteredReplyMsg",
        43 => "CSendUserIsTypingMsg",
        57 => "CRegisteredNumbersMsg",
        59 => "CUnregisteredNumberMsg",
        68 => "CIsRegisteredNumberReplyMsg",
        74 => "CSendMessageReplyMsg",
        75 => "CMessageReceivedMsg",
        85 => "CMessageDeliveredMsg",
        90 => "CLoginChallengeMsg",
        92 => "CLoginDoneMsg",
        98 => "CCreateGroupReplyMsg",
        101 => "CGroupMessageReceivedMsg",
        102 => "CSendGroupUserIsTypingMsg",
        105 => "CGetGroupInfoReplyMsg",
        107 => "CGroupAddMemberReplyMsg",
        109 => "CGroupLeaveReplyMsg",
        113 => "CServerConfigUpdate",
        114 => "CGroupChangedMsg",
        118 => "CUpdateUserPhotoReplyMsg",
        120 => "CSessionSyncNotify",
        130 => "CSyncGroupReplyMsg",
        134 => "CGetRecentMessagesReplyMsg",
        136 => "CChangeGroupSettingsReplyMsg",
        137 => "CMessagesSynchedMsg",
        138 => "CGroupSynchedMsg",
        144 => "CSyncMessagesReplyMsg",
        154 => "CChangeConversationSettingsReplyMsg",
        159 => "CGetLastOnlineReplyMsg",
        161 => "CUpdateSelfUserDetailsMsg",
        164 => "CSyncConversationReplyMsg",
        166 => "CConversationSynchedMsg",
        170 => "CSecondaryRegisteredNotify",
        176 => "CBillingTokenReplyMsg",
        180 => "CChangeLastOnlineSettingsReplyMsg",
        185 => "CRecoverGroupsReplyMsg",
        190 => "CChangeReadNotificationsSettingsReplyMsg",
        191 => "CSecondaryUnregisteredNotify",
        195 => "CBlockGroupInviteReplyMsg",
        205 => "CGroupAddMembersReplyMsg",
        207 => "CValidateGroupUriReplyMsg",
        209 => "CGroupAddWatchersReplyMsg",
        212 => "CSendActionOnPGReplyMsg",
        213 => "CSyncActionOnPGMsg",
        216 => "CAuthenticateAppReplyMsg",
        217 => "CUpdatePublicGroupsMsg",
        219 => "CUpdateBlockListReplyMsg",
        221 => "CChangeGroupAttributesReplyMsg",
        222 => "CPGMessageReceivedMsg",
        223 => "CPGChangeReceivedMsg",
        227 => "CGetPublicGroupInfoReplyMsg",
        242 => "CSendPublicGroupInviteReplyMsg",
        253 => "CGetUserActivityReplyMsg",
        256 => "CChangeUserActivitySettingsReplyMsg",
        258 => "CGetUserAppsReplyMsg",
        259 => "CWebNotificationMsg",
        265 => "CUpdateUnsavedContactDetailsMsg",
        269 => "CDeleteGlobalMessageReplyMsg",
        271 => "CGroupRemoveMembersReplyMsg",
        279 => "CShareDeltaAddressBookReplyMsg",
        280 => "CAddressBookDeltaNotify",
        283 => "CSecureSecondaryRequestMsg",
        286 => "CSecureSecondaryStatusMsg",
        287 => "CSecureSecondaryReplyMsg",
        290 => "CSecurePrimaryNotifyMsg",
        291 => "CSecureSecretSyncIndMsg",
        296 => "CSecureActivationCodeReceiveMsg",
        299 => "CSecureSecondaryUpgradeReplyMsg",
        305 => "CEnd2EndRecvStartSessionMsg",
        306 => "CEnd2EndRecvSecureMsg",
        312 => "CEnd2EndRecvSecureGroupMsg",
        319 => "CShareSecureMessagePrekeysRequestMsg",
        321 => "CEnd2EndKeySync1Msg",
        323 => "CEnd2EndKeySync2Msg",
        327 => "CEnd2EndUnsecureGroupReplyMsg",
        329 => "CEnd2EndSecurePlainGroupReplyMsg",
        337 => "CGroupMessageLike",
        341 => "CSecondaryDeviceNotifyMsg",
        342 => "CSecondaryContactSharedMsg",
        345 => "CEnd2EndSessionNotifyMsg",
        351 => "CEnd2EndInitiateSecondarySyncReplyMsg",
        353 => "CEnd2EndSecondarySyncStatusMsg",
        357 => "CEnd2EndTrustNotifyMsg",
        361 => "CDeleteMessageReplyMsg",
        362 => "CDeletedMessageMsg",
        369 => "CSendBannerToClientMsg",
        372 => "CGetPersonalProfileReplyMsg",
        374 => "CQueryDestOperationSupportReplyMsg",
        382 => "CSyncPeerTrustTimestampRecvMsg",
        384 => "CGetSecondaryDeviceDetailsReplyMsg",
        399 => "CGetAppDetailsReplyMsg",
        410 => "CAddressBookForSecondaryV2Msg",
        413 => "CGetUsersDetailsV2ReplyMsg",
        423 => "CAddressBookDeltaUpdateV2Msg",
        425 => "CGetPublicAccountInfoAltReplyMsg",
        429 => "CGetPublicAccountInfoReplyMsg",
        431 => "CPublicAccountSubscriberUpdateReplyMsg",
        433 => "CRefreshPublicAccountTokenReplyMsg",
        435 => "CSendConversationStatusReplyMsg",
        448 => "CRecoverChatsExtReplyMsg",
        450 => "CRecoverGroupChatsReplyMsg",
        452 => "CRecoverPublicAccountsReplyMsg",
        459 => "CValidatePublicAccountFieldsReplyMsg",
        461 => "CPublicAccountNotifyMsg",
        472 => "CLateErrorOnReceivedMessageReplyMsg",
        479 => "CSecretChatSendEventReplyMsg",
        480 => "CSecretChatReceivedEventMsg",
        484 => "CSyncDataToMyDevicesReplyMsg",
        485 => "CSyncDataFromMyOtherDeviceMsg",
        488 => "CCreateGroupInviteReplyMsg",
        490 => "CAcceptGroupInviteReplyMsg",
        494 => "CRevokeGroupInviteReplyMsg",
        496 => "CGroupInviteNotify1Msg",
        498 => "CGroupInviteNotify2Msg",
        502 => "CRegisterViberIdReplyMsg",
        504 => "CGetViberIdReplyMsg",
        506 => "CCheckEmailStatusReplyMsg",
        512 => "CChangeViberIdEmailReplyMsg",
        513 => "CViberIdChangedMsg",
        516 => "CSendActionToBotReplyMsg",
        520 => "CCreateGroup2InviteReplyMsg",
        522 => "CRevokeGroup2InviteReplyMsg",
        524 => "CCheckGroup2InviteReplyMsg",
        526 => "CGetGroup2AccessTokenReplyMsg",
        529 => "CGetDownloadDetailsReplyMsg",
        531 => "CUpdateCommunitySettingsReplyMsg",
        533 => "CGdprCommandReplyMsg",
        535 => "CUpdateCommunityPrivilegesReplyMsg",
        537 => "CGetEncryptedMIDsReplyMsg",
        541 => "CGetUserDateOfBirthReplyMsg",
        543 => "CGetAdInfoReplyMsg",
        545 => "CBillingTokenByMidReplyMsg",
        547 => "CGroupBanUserReplyMsg",
        710 => "CSendInternalMsgReply",
        711 => "CRecvInternalMsg",
        715 => "CUpdateMyCommunitySettingsReplyMsg",
        717 => "CCheckAllowsM2MChatReplyMsg",
        719 => "CGetCommonCommunitiesReplyMsg",
        721 => "CGetMyCommunitySettingsReplyMsg",
        722 => "CSecureSecondaryRegistrationFailureMsg",
        725 => "CMessageReceivedReplyableAckReplyMsg",
        727 => "CGetInviteLinksReplyMsg",
        729 => "CGetPersonalDetailsReplyMsg",
        735 => "CUpdateMuteGroupsReplyMsg",
        737 => "CGetSettingsReplyMsg",
        739 => "CGetMoreUsersInfoReplyMsg",
        743 => "CSendStatsActionReplyMsg",
        816 => "CGetScheduledMessagesReplyMsg",
        817 => "CScheduledMessagesUpdatedMsg",
        819 => "CResetPINCodeReplyMsg",
        825 => "CChangeG2TypeReplyMsg",
        827 => "CGetBlockListReplyMsg",
        831 => "CChangeG2SettingsReplyMsg",
        833 => "CConvertEMIDsReplyMsg",
        835 => "CClientTokenReplyMsg",
        837 => "CGetG2ServiceAuthTokenReplyMsg",
        839 => "CChangeG2MessageSettingsReplyMsg",
        842 => "CChangeUserPGSettingsReplyMsg",
        844 => "CGetUserPGSettingsReplyMsg",
        846 => "CRequestSendAgainReplyMsg",
        847 => "CSendAgainMessagesMsg",
        852 => "CReportRakutenConnectReplyMsg",
        853 => "CNTCUpdateReplyMsg",
        857 => "CUpdateViberPlusSettingsReplyMsg",
        _ => return None,
    })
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
            let last_online_ms = if raw_ts == 0 || raw_ts == u64::MAX || raw_ts == u32::MAX as u64 {
                0
            } else if (1_000_000_000_000..=4_102_444_800_000).contains(&raw_ts) {
                raw_ts as i64
            } else if (1_000_000_000..=4_102_444_800).contains(&raw_ts) {
                (raw_ts * 1000) as i64
            } else {
                0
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
/// Writes `CGroupAttributes` (`0x14129d4d0` -> `0x14129ec40` -> `0x141305800`):
/// `GroupName, Filler, GroupUri, IconID(u64), BackgroundID(u64), TagLine, Tags, lon, lat, Country, GroupType(u32), PgAndSearchFlags(u32), PgAndSearchFlagsToSet(u32)`.
fn write_group_attributes(w: &mut Writer, group_name: &str, group_type: u32) {
    w.write_string(group_name);
    w.write_string(""); // Filler
    w.write_string(""); // GroupUri
    w.write_u64(0); // IconID
    w.write_u64(0); // BackgroundID
    w.write_string(""); // TagLine
    w.write_u16(0); // Tags
    w.write_i32(0); // lon
    w.write_i32(0); // lat
    w.write_string(""); // Country
    w.write_u32(group_type); // GroupType
    w.write_u32(0); // PgAndSearchFlags
    w.write_u32(0); // PgAndSearchFlagsToSet
}

/// `CCreateGroupMsg` (opcode 97 / `0x61`, verified 1:1 against `0x1411b38a0` + `0x141270340`):
/// `UDID[20], Context(u32), Members(ArrayU16<String>), GroupAttributes, ChatType(u16), TimebombInSec(u32), PgSearchExFlags(u64)`.
pub fn encode_create_group(udid: &[u8; 20], name: &str, members: &[String], seq: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u32(seq); // Context
    w.write_string_array_u16(members);
    write_group_attributes(&mut w, name, 1);
    w.write_u16(0); // ChatType
    w.write_u32(0); // TimebombInSec
    w.write_u64(0); // PgSearchExFlags
    w.into_bytes()
}

/// `CCreateGroupReplyMsg` (opcode 98 / `0x62`, verified 1:1 against `0x1411b3bb0` + `0x14129f040`):
/// `UDID[20], Status(u32), Context(u32), GroupID(u64), NotFoundMembers(ArrayU16<String>), GroupType(u8)`.
#[derive(Debug, Clone)]
pub struct CreateGroupReplyMsg {
    pub status: u32,
    pub seq: u32,
    pub group_id: u64,
}

impl CreateGroupReplyMsg {
    pub fn decode(buf: &[u8]) -> Result<Self, CodecError> {
        let mut r = Reader::new(buf);
        let _udid = r.read_fixed::<20>()?;
        let status = r.read_u32_or_default();
        let seq = r.read_u32_or_default(); // Context
        let group_id = r.read_u64_or_default();
        Ok(Self {
            status,
            seq,
            group_id,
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

/// `CChangeGroupAttributesMsg` (opcode 220 / `0xdc`, verified 1:1 against `0x1411c3440`) — rename group:
/// `UDID[20], GroupID(u64), Seq(u32), CurRevision(u32), ChangedFlags(u16), GroupAttributes`.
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
    w.write_u32(0); // CurRevision
    w.write_u16(1); // ChangedFlags: bit 0 = name changed
    write_group_attributes(&mut w, new_name, 0);
    w.into_bytes()
}

/// `CUpdateBlockListMsg` (opcode 218 / `0xda`, verified 1:1 against `0x1411c2f40`):
/// `UDID[20], sequence(u32), blockedNumbers(ArrayU16<String>), blockedNumbersWithFlags(ArrayU16<(String, u32)>)`.
pub fn encode_update_block_list(udid: &[u8; 20], seq: u32, blocked_numbers: &[String]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_raw(udid);
    w.write_u32(seq);
    w.write_string_array_u16(blocked_numbers);
    w.write_u16(blocked_numbers.len().min(u16::MAX as usize) as u16);
    for num in blocked_numbers.iter().take(u16::MAX as usize) {
        w.write_string(num);
        w.write_u32(1); // blockingFlag: enum(u32)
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
        w.write_u32(1); // revision
        w.write_u32(2); // num_watchers
        w.write_u32(3); // last_msg_id
        w.write_u8(7); // last_media_type
        w.write_string("Latest promo post"); // last_msg_text
        w.write_string("enc_phone_1"); // sender_encrypted_phone
        w.write_u64(55555); // last_token_of_msgs
        w.write_u64(1_700_000_000); // last_timestamp_of_msgs
        w.write_u64(99999); // most_recent_token
        w.write_u16(0); // pg_roles
        w.write_u16(1); // group2_info count
        w.write_u64(67890);
        w.write_u32(0);
        w.write_u32(0);
        w.write_u32(0);
        w.write_u8(2);
        w.write_string("Community post 2");
        w.write_string("enc_phone_2");
        w.write_u64(77777);
        w.write_u64(1_700_000_100);
        w.write_u16(1); // group_role
        w.write_u8(1); // user_subscribe_state
        w.write_string("g2_tok"); // group2_access_token
        w.write_u16(0); // more_info map_count
        let decoded = UpdatePublicGroupsMsg::decode(&w.into_bytes()).expect("decode 217");
        assert_eq!(decoded.most_recent_token, 99999);
        assert_eq!(decoded.groups.len(), 2);
        assert_eq!(decoded.groups[0].group_id, 12345);
        assert_eq!(decoded.groups[0].last_msg_text, "Latest promo post");
        assert_eq!(decoded.groups[0].last_msg_token, 55555);
        assert_eq!(decoded.groups[1].group_id, 67890);
        assert_eq!(decoded.groups[1].last_msg_text, "Community post 2");
        assert_eq!(decoded.groups[1].last_msg_token, 77777);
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

    #[test]
    fn repeating_opcodes_exact_wire_codecs_and_acks() {
        let udid = [0x42u8; 20];

        // 1. OP 6 KeepAlive & OP 89 SecureLogin carry last_pg_token
        let pg_tok = 6315450607985499623u64;
        let ka = encode_keep_alive_with_pg_token(pg_tok);
        assert_eq!(ka.len(), 45);
        assert_eq!(u64::from_le_bytes(ka[10..18].try_into().unwrap()), pg_tok);
        let sl = encode_secure_login_with_pg_token(0, &udid, SYSTEM_TYPE_WINDOWS_DESKTOP, pg_tok);
        assert_eq!(sl.len(), 84);
        assert_eq!(u64::from_le_bytes(sl[63..71].try_into().unwrap()), pg_tok);

        // 2. OP 166 CConversationSynchedMsg -> OP 165 ACK
        assert_eq!(OP_CONVERSATION_SYNCHED_ACK, 165);
        let mut w = Writer::new();
        w.write_raw(&udid);
        w.write_string("+375291112233");
        w.write_u64(999_888);
        w.write_u32(2);
        let cs = ConversationSynchedMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(cs.peer_number, "+375291112233");
        assert_eq!(cs.last_message_token, 999_888);
        assert_eq!(cs.flags, 2);
        let ack165 = encode_conversation_synched_ack(&udid, &cs.peer_number, cs.last_message_token, cs.flags);
        let mut r165 = Reader::new(&ack165);
        assert_eq!(r165.read_fixed::<20>().unwrap(), udid);
        assert_eq!(r165.read_string().unwrap(), "+375291112233");
        assert_eq!(r165.read_u64().unwrap(), 999_888);
        assert_eq!(r165.read_u32().unwrap(), 2);

        // 3. OP 259 CWebNotificationMsg -> OP 260 ACK (28 bytes)
        let mut w = Writer::new();
        w.write_raw(&udid);
        w.write_u64(123456789);
        w.write_string("hello");
        w.write_u32(7);
        let wn = WebNotificationMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(wn.token, 123456789);
        assert_eq!(wn.notification, "hello");
        let ack260 = encode_web_notification_ack(&udid, wn.token);
        assert_eq!(ack260.len(), 28);
        assert_eq!(u64::from_le_bytes(ack260[20..28].try_into().unwrap()), 123456789);

        // 4. OP 265 CUpdateUnsavedContactDetailsMsg (Flags is u8!) -> OP 266 ACK (28 bytes)
        let mut w = Writer::new();
        w.write_raw(&udid);
        w.write_u64(777_000);
        w.write_string("+375291112233");
        w.write_string("dl_av");
        w.write_string("Bob");
        w.write_u8(1); // Flags: enum(u8)
        w.write_string("+375299998877"); // NewPhoneNumber
        let uc = UpdateUnsavedContactDetailsMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(uc.token, 777_000);
        assert_eq!(uc.phone_number, "+375291112233");
        assert_eq!(uc.download_id, "dl_av");
        assert_eq!(uc.client_name, "Bob");
        assert_eq!(uc.flags, 1);
        assert_eq!(uc.new_phone_number, "+375299998877");
        assert_eq!(encode_update_unsaved_contact_details_ack(&udid, uc.token).len(), 28);

        // 5. OP 337 CGroupMessageLike (NO UDID!) -> OP 338 ACK (8 bytes like_token)
        let mut w = Writer::new();
        w.write_u64(6011445439423341087); // group_id
        w.write_u64(6315450000000000001); // like_token
        w.write_u64(6315449999999999999); // message_token
        w.write_string("+375291112233"); // sender
        w.write_u32(0); // flags
        w.write_u8(1); // action = like
        w.write_u64(1797680000); // time_sent
        w.write_u32(0); // action_type
        w.write_u32(1); // reaction
        w.write_u32(0); // prev_reaction
        w.write_string("🔥"); // emoji
        let like = GroupMessageLikeMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(like.group_id, 6011445439423341087);
        assert_eq!(like.like_token, 6315450000000000001);
        assert_eq!(like.message_token, 6315449999999999999);
        assert_eq!(like.action, 1);
        assert_eq!(like.emoji, "🔥");
        let ack338 = encode_group_message_like_ack(like.like_token);
        assert_eq!(ack338.len(), 8);
        assert_eq!(u64::from_le_bytes(ack338.try_into().unwrap()), 6315450000000000001);

        // 6. OP 382 CSyncPeerTrustTimestampRecvMsg -> OP 347 ACK (8 bytes token)
        let mut w = Writer::new();
        w.write_u32(1); // count
        w.write_string("peer_mid==");
        w.write_u8(1); // trusted
        w.write_raw(&[0xABu8; 32]); // key_hash
        w.write_u64(1797680000); // timestamp
        w.write_u64(6315450111222333444); // token
        let pt = SyncPeerTrustTimestampRecvMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(pt.entries.len(), 1);
        assert_eq!(pt.entries[0].peer, "peer_mid==");
        assert!(pt.entries[0].trusted);
        assert_eq!(pt.token, 6315450111222333444);
        assert_eq!(
            u64::from_le_bytes(encode_sync_peer_trust_timestamp_ack(pt.token).try_into().unwrap()),
            6315450111222333444
        );

        // 7. OP 362 CDeletedMessageMsg (with PeerNumber before GroupID & MessageToken) -> OP 363 ACK
        let mut w = Writer::new();
        w.write_raw(&udid);
        w.write_string("+375291112233");
        w.write_u64(0);
        w.write_u64(555_666);
        let dm = DeletedMessageMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(dm.peer_number, "+375291112233");
        assert_eq!(dm.message_token, 555_666);
        assert_eq!(encode_deleted_message_ack(&udid, dm.message_token).len(), 28);

        // 8. OP 369/370, OP 711/712, OP 847/848
        assert_eq!(encode_send_banner_to_client_ack(42, 0).len(), 9);
        assert_eq!(encode_recv_internal_msg_ack(42).len(), 8);
        assert_eq!(encode_send_again_messages_ack(42).len(), 8);
        assert_eq!(non_call_opcode_name(382), Some("CSyncPeerTrustTimestampRecvMsg"));
        assert_eq!(non_call_opcode_name(46), None); // call opcode excluded

        // 9. OP 335 CLikeGroupMessage encoder (UDID, sender, MessageToken, GroupId, Seq, Action, ...)
        let like_bytes = encode_like_group_message(&udid, "+375291112233", 12345, 999888, 7, 1, 0, 0, "👍");
        let mut lr = Reader::new(&like_bytes);
        assert_eq!(lr.read_fixed::<20>().unwrap(), udid);
        assert_eq!(lr.read_string().unwrap(), "+375291112233");
        assert_eq!(lr.read_u64().unwrap(), 999888); // MessageToken first
        assert_eq!(lr.read_u64().unwrap(), 12345); // GroupId second
        assert_eq!(lr.read_u32().unwrap(), 7); // Seq
        assert_eq!(lr.read_u8().unwrap(), 1); // Action
        assert!(lr.read_u64().unwrap() > 1_000_000_000_000); // TimeSent ms
        assert_eq!(lr.read_u64().unwrap(), 0); // ClientMediaType
        assert_eq!(lr.read_string().unwrap(), ""); // MediaTypeExtraData
        assert_eq!(lr.read_u32().unwrap(), 0); // ActionType
        assert_eq!(lr.read_u32().unwrap(), 0); // Reaction
        assert_eq!(lr.read_u32().unwrap(), 0); // PrevReaction
        assert_eq!(lr.read_string().unwrap(), "👍"); // EmojiReaction
        assert_eq!(lr.read_string().unwrap(), ""); // PrevEmojiReaction

        // 10. OP 159 CGetLastOnlineReplyMsg decoder (online, sec, ms, sentinel)
        let mut w = Writer::new();
        w.write_raw(&udid);
        w.write_u16(3);
        w.write_string("+375291112233");
        w.write_u8(1);
        w.write_u64(0);
        w.write_string("+375294445566");
        w.write_u8(0);
        w.write_u64(1_797_785_000);
        w.write_string("+375297778899");
        w.write_u8(0);
        w.write_u64(u64::MAX);
        w.write_u32(42);
        w.write_u8(0);
        let lo = GetLastOnlineReplyMsg::decode(&w.into_bytes()).unwrap();
        assert_eq!(lo.entries.len(), 3);
        assert!(lo.entries[0].is_online);
        assert_eq!(lo.entries[0].last_online_ms, 0);
        assert!(!lo.entries[1].is_online);
        assert_eq!(lo.entries[1].last_online_ms, 1_797_785_000_000);
        assert!(!lo.entries[2].is_online);
        assert_eq!(lo.entries[2].last_online_ms, 0);

        // 11. OP 398/399 CGetAppDetailsMsg encoder & CGetAppDetailsReplyMsg decoder (multi-item)
        let req398 = encode_get_app_details(&udid, &[13433, 12845, 4733], 77);
        assert_eq!(req398.len(), 20 + 2 + 12 + 4);
        let mut w399 = Writer::new();
        w399.write_raw(&udid);
        w399.write_u16(2);
        for (aid, name, cdata) in [
            (13433u32, "GREEN", r#"{"biz_desc":"GREEN"}"#),
            (12845u32, "evroopt.by", r#"{"parent_id":"1252"}"#),
        ] {
            w399.write_u32(aid);
            w399.write_u16(2);
            w399.write_string(name);
            w399.write_string(cdata);
            w399.write_u8(0);
            w399.write_string("");
            w399.write_string("");
            w399.write_u32(1);
            w399.write_u8(1);
            w399.write_u8(0);
        }
        w399.write_u32(0);
        w399.write_u32(77);
        let rep399 = GetAppDetailsReplyMsg::decode(&w399.into_bytes()).unwrap();
        assert_eq!(rep399.seq, 77);
        assert_eq!(rep399.apps.len(), 2);
        assert_eq!(rep399.apps[0].app_id, 13433);
        assert_eq!(rep399.apps[0].name, "GREEN");
        assert!(rep399.apps[0].replyable);
        assert_eq!(rep399.apps[1].app_id, 12845);
        assert_eq!(rep399.apps[1].name, "evroopt.by");
    }

    #[test]
    fn audited_wire_offsets_match_viber_29_9_2() {
        let udid = [0x55u8; 20];

        // 1. OP 101 CGroupMessageReceivedMsg (single Thumbnail, exact MsgInfo after Duration/UploadDuration)
        let mut w101 = Writer::new();
        w101.write_raw(&udid);
        w101.write_u64(5001);
        w101.write_string("Dev Chat");
        w101.write_u64(900001);
        w101.write_string("+375291112233");
        w101.write_string("hello");
        w101.write_u64(1_798_000_000);
        w101.write_u32(0);
        w101.write_u32(12);
        w101.write_string("Alice");
        w101.write_u64(1_798_000_001);
        w101.write_i32(0);
        w101.write_i32(0);
        w101.write_u8(1);
        w101.write_string("bucket");
        w101.write_string("dlid-1");
        w101.write_bytes_u16(&[0xFF, 0xD8, 0xFF]); // single Thumbnail
        w101.write_u32(15); // Duration
        w101.write_u32(2); // UploadDuration
        w101.write_string(r#"{"caption":"ok"}"#); // MsgInfo
        let m101 = GroupMessageReceivedMsg::decode(&w101.into_bytes()).unwrap();
        assert_eq!(m101.thumbnail, vec![0xFF, 0xD8, 0xFF]);
        assert_eq!(m101.duration, 15);
        assert_eq!(m101.msg_info, r#"{"caption":"ok"}"#);

        // 2. OP 222 CPGMessageReceivedMsg (SeqInPG + Revision + EncryptedPhone + ClientName + Text)
        let mut w222 = Writer::new();
        w222.write_raw(&udid);
        w222.write_u64(6002);
        w222.write_string("News Channel");
        w222.write_u64(900002);
        w222.write_u32(42); // SeqInPG
        w222.write_u32(9); // Revision
        w222.write_string("enc_sender");
        w222.write_string("Editor");
        w222.write_string("Breaking news");
        w222.write_u64(1_798_000_005);
        w222.write_u32(0);
        w222.write_i32(0);
        w222.write_i32(0);
        w222.write_u8(0);
        w222.write_string("");
        w222.write_string("");
        w222.write_bytes_u16(&[]);
        w222.write_u32(0);
        w222.write_u32(0);
        w222.write_string(r#"{"rich":true}"#);
        w222.write_u8(2);
        w222.write_string("tok_g2");
        w222.write_string("sender_av_dl");
        w222.write_string("Real Sender");
        let m222 = PgMessageReceivedMsg::decode(&w222.into_bytes()).unwrap();
        assert_eq!(m222.base.group_id, 6002);
        assert_eq!(m222.base.seq_in_pg, 42);
        assert_eq!(m222.revision, 9);
        assert_eq!(m222.base.text, "Breaking news");
        assert_eq!(m222.base.msg_info, r#"{"rich":true}"#);
        assert_eq!(m222.sender_download_id, "sender_av_dl");
        assert_eq!(m222.sender_name, "Real Sender");

        // 3. OP 223 CPGChangeReceivedMsg (starts with ToUDID[20]!)
        let mut w223 = Writer::new();
        w223.write_raw(&udid);
        w223.write_u64(4715438934170181351);
        w223.write_string("Old Name");
        w223.write_string("Admin");
        w223.write_string("enc_admin");
        w223.write_u64(1_798_116_343);
        w223.write_u32(15); // Revision
        w223.write_u64(6316867604862495999); // Token
        w223.write_u32(100); // SeqInPG
        w223.write_u16(3); // Flags
        w223.write_u8(1); // MsgType
        w223.write_u16(0); // Members
        w223.write_string("New Channel Name");
        w223.write_string("new-uri");
        w223.write_string("icon-dl-42");
        w223.write_string("");
        w223.write_string("");
        w223.write_u16(0); // Tags
        w223.write_i32(0);
        w223.write_i32(0);
        w223.write_string("BY");
        w223.write_u32(2);
        w223.write_u32(15);
        w223.write_u16(0);
        w223.write_u32(512); // NumWatchers
        let m223 = PgChangeReceivedMsg::decode(&w223.into_bytes()).unwrap();
        assert_eq!(m223.group_id, 4715438934170181351);
        assert_eq!(m223.token, 6316867604862495999);
        assert_eq!(m223.revision, 15);
        assert_eq!(m223.group_name, "New Channel Name");
        assert_eq!(m223.icon_download_id, "icon-dl-42");
        assert_eq!(m223.num_watchers, 512);

        // 4. OP 161 CUpdateSelfUserDetailsMsg (DownloadID BEFORE Name, Flags u8)
        let mut w161 = Writer::new();
        w161.write_raw(&udid);
        w161.write_u64(111222);
        w161.write_string("0-02-avatar");
        w161.write_string("Matveu");
        w161.write_u8(2);
        let m161 = UpdateSelfUserDetailsMsg::decode(&w161.into_bytes()).unwrap();
        assert_eq!(m161.download_id, "0-02-avatar");
        assert_eq!(m161.display_name, "Matveu");
        assert_eq!(m161.flags, 2);

        // 5. OP 137 CMessagesSynchedMsg ((Token, PeerNum) and (Token, GroupID))
        let mut w137 = Writer::new();
        w137.write_raw(&udid);
        w137.write_u16(1);
        w137.write_u64(777);
        w137.write_string("+375291112233");
        w137.write_u16(0);
        w137.write_u16(1);
        w137.write_u64(888);
        w137.write_u64(9999);
        w137.write_u16(0);
        let m137 = MessagesSynchedMsg::decode(&w137.into_bytes()).unwrap();
        assert_eq!(m137.read_tokens, vec![("+375291112233".to_string(), 777)]);
        assert_eq!(m137.read_group_tokens, vec![(9999, 888)]);

        // 6. OP 213 CSyncActionOnPGMsg (ActionToken after SeqInPG + ClientAction)
        let mut w213 = Writer::new();
        w213.write_raw(&udid);
        w213.write_u64(1001);
        w213.write_u64(2002); // MessageToken
        w213.write_u32(3); // SeqInPG
        w213.write_u8(1); // ClientAction
        w213.write_u64(3003); // ActionToken
        let m213 = SyncActionOnPgMsg::decode(&w213.into_bytes()).unwrap();
        assert_eq!(m213.message_token, 2002);
        assert_eq!(m213.action_token, 3003);

        // 7. OP 423 CAddressBookDeltaUpdateV2Msg (New + Changed + Deleted + MessageToken)
        let mut w423 = Writer::new();
        w423.write_raw(&udid);
        w423.write_u32(10); // BaseRevision
        w423.write_u32(11); // Revision
        w423.write_u16(1); // NewPhones
        w423.write_string("mid1==");
        w423.write_string("vid1");
        w423.write_string("+375291110000");
        w423.write_string("New Contact");
        w423.write_string("New Contact");
        w423.write_string("av1");
        w423.write_u16(0); // MoreInfo
        w423.write_u32(0); // Flags
        w423.write_u16(0); // ChangedPhones
        w423.write_u16(1); // DeletedPhones
        w423.write_string("+375290000000");
        w423.write_u64(423_999);
        let m423 = AddressBookDeltaUpdateV2Msg::decode(&w423.into_bytes()).unwrap();
        assert_eq!(m423.base_revision, 10);
        assert_eq!(m423.revision, 11);
        assert_eq!(m423.message_token, 423_999);
        assert_eq!(m423.contacts.len(), 2);
        assert!(!m423.contacts[0].deleted);
        assert_eq!(m423.contacts[0].client_name, "New Contact");
        assert!(m423.contacts[1].deleted);
        assert_eq!(m423.contacts[1].phone_number, "+375290000000");

        // 8. OP 481 ACK (10 bytes: Token u64 + Flags u16) & OP 827 (Status u8!)
        assert_eq!(encode_secret_chat_received_event_ack(123, 4).len(), 10);
        let mut w827 = Writer::new();
        w827.write_u32(7);
        w827.write_u8(0); // Status u8
        w827.write_u16(1);
        w827.write_string("+375291234567");
        w827.write_u16(1);
        w827.write_string("External:999");
        let m827 = GetBlockListReplyMsg::decode(&w827.into_bytes()).unwrap();
        assert_eq!(m827.status, 0);
        assert_eq!(m827.blocked_numbers, vec!["+375291234567", "External:999"]);

        // 9. OP 97/98 CreateGroup & OP 218 UpdateBlockList (blockingFlag u32)
        let mut w98 = Writer::new();
        w98.write_raw(&udid);
        w98.write_u32(0); // Status
        w98.write_u32(55); // Context
        w98.write_u64(888888); // GroupID
        let m98 = CreateGroupReplyMsg::decode(&w98.into_bytes()).unwrap();
        assert_eq!(m98.status, 0);
        assert_eq!(m98.seq, 55);
        assert_eq!(m98.group_id, 888888);

        let b218 = encode_update_block_list(&udid, 1, &["+1".to_string()]);
        let mut r218 = Reader::new(&b218);
        assert_eq!(r218.read_fixed::<20>().unwrap(), udid);
        assert_eq!(r218.read_u32().unwrap(), 1);
        assert_eq!(r218.read_u16().unwrap(), 1);
        assert_eq!(r218.read_string().unwrap(), "+1");
        assert_eq!(r218.read_u16().unwrap(), 1);
        assert_eq!(r218.read_string().unwrap(), "+1");
        assert_eq!(r218.read_u32().unwrap(), 1);
        assert!(r218.is_eof());
    }
}
