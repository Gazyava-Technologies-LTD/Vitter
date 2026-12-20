//! C ABI exports for Flutter `dart:ffi` across Windows, macOS, and Linux.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::engine::VitterEngine;

static ENGINE: OnceLock<Mutex<Option<VitterEngine>>> = OnceLock::new();

fn engine_slot() -> &'static Mutex<Option<VitterEngine>> {
    ENGINE.get_or_init(|| Mutex::new(None))
}

unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

fn to_c_json<T: serde::Serialize>(val: &T) -> *mut c_char {
    let json = serde_json::to_string(val).unwrap_or_else(|_| "null".to_string());
    CString::new(json)
        .unwrap_or_else(|_| CString::new("null").unwrap())
        .into_raw()
}

#[no_mangle]
pub unsafe extern "C" fn vitter_init(data_dir: *const c_char) -> c_int {
    let dir = cstr_to_string(data_dir);
    if dir.is_empty() {
        return -1;
    }
    let mut guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -2,
    };
    if guard.is_some() {
        return 0;
    }
    match VitterEngine::start(PathBuf::from(dir)) {
        Ok(eng) => {
            *guard = Some(eng);
            0
        }
        Err(_) => -3,
    }
}

#[no_mangle]
pub extern "C" fn vitter_start_qr_login() -> c_int {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.start_qr_login();
        0
    } else {
        -2
    }
}

#[no_mangle]
pub extern "C" fn vitter_poll_event() -> *mut c_char {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        if let Some(ev) = eng.poll_event() {
            return to_c_json(&ev);
        }
    }
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn vitter_get_status() -> *mut c_char {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        to_c_json(&eng.get_status())
    } else {
        std::ptr::null_mut()
    }
}

#[no_mangle]
pub extern "C" fn vitter_get_chats() -> *mut c_char {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        to_c_json(&eng.list_chats())
    } else {
        to_c_json(&Vec::<()>::new())
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_get_messages(
    chat_id: *const c_char,
    limit: i64,
    before_timestamp: i64,
) -> *mut c_char {
    let cid = cstr_to_string(chat_id);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        let before = if before_timestamp > 0 {
            Some(before_timestamp)
        } else {
            None
        };
        to_c_json(&eng.list_messages(&cid, limit.clamp(1, 200), before))
    } else {
        to_c_json(&Vec::<()>::new())
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_get_participants(chat_id: *const c_char) -> *mut c_char {
    let cid = cstr_to_string(chat_id);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        to_c_json(&eng.list_participants(&cid))
    } else {
        to_c_json(&Vec::<()>::new())
    }
}

#[no_mangle]
pub extern "C" fn vitter_get_contacts() -> *mut c_char {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        to_c_json(&eng.list_contacts())
    } else {
        to_c_json(&Vec::<()>::new())
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_send_message(
    chat_id: *const c_char,
    text: *const c_char,
) -> c_int {
    let cid = cstr_to_string(chat_id);
    let body = cstr_to_string(text);
    if cid.is_empty() || body.is_empty() {
        return -1;
    }
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -2,
    };
    if let Some(eng) = guard.as_ref() {
        eng.send_message(cid, body);
        0
    } else {
        -3
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_send_typing(chat_id: *const c_char, active: c_int) -> c_int {
    let cid = cstr_to_string(chat_id);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.send_typing(cid, active != 0);
        0
    } else {
        -2
    }
}

#[no_mangle]
pub extern "C" fn vitter_request_group_info(group_id: u64) -> c_int {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.request_group_info(group_id);
        0
    } else {
        -2
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_request_users_details(
    user_ids_json: *const c_char,
    input_type: u8,
) -> c_int {
    let raw = cstr_to_string(user_ids_json);
    let ids: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
    if ids.is_empty() {
        return -1;
    }
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -2,
    };
    if let Some(eng) = guard.as_ref() {
        eng.request_users_details(ids, input_type);
        0
    } else {
        -3
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_mark_chat_read(chat_id: *const c_char) -> c_int {
    let cid = cstr_to_string(chat_id);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.mark_chat_read(cid);
        0
    } else {
        -2
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_download_media(
    download_id: *const c_char,
    bucket: *const c_char,
    is_photo: c_int,
) -> c_int {
    let dlid = cstr_to_string(download_id);
    let b = cstr_to_string(bucket);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.download_media(dlid, b, is_photo != 0);
        0
    } else {
        -2
    }
}

#[no_mangle]
pub extern "C" fn vitter_sync_all() -> c_int {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.sync_all();
        0
    } else {
        -2
    }
}

#[no_mangle]
pub extern "C" fn vitter_logout() -> c_int {
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.logout();
        0
    } else {
        -2
    }
}

#[no_mangle]
pub extern "C" fn vitter_shutdown() -> c_int {
    let mut guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.take() {
        eng.shutdown();
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn vitter_get_chat_media(
    chat_id: *const c_char,
    kind: *const c_char,
    limit: i64,
) -> *mut c_char {
    let cid = cstr_to_string(chat_id);
    let k = cstr_to_string(kind);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        to_c_json(&eng.list_chat_media(&cid, &k, limit.clamp(1, 200)))
    } else {
        to_c_json(&Vec::<()>::new())
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_search_messages(
    chat_id: *const c_char,
    query: *const c_char,
    limit: i64,
) -> *mut c_char {
    let cid = cstr_to_string(chat_id);
    let q = cstr_to_string(query);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    if let Some(eng) = guard.as_ref() {
        to_c_json(&eng.search_messages(&cid, &q, limit.clamp(1, 200)))
    } else {
        to_c_json(&Vec::<()>::new())
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_set_chat_muted(chat_id: *const c_char, muted: c_int) -> c_int {
    let cid = cstr_to_string(chat_id);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.set_chat_muted(&cid, muted != 0);
        0
    } else {
        -2
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_set_chat_pinned(chat_id: *const c_char, pinned: c_int) -> c_int {
    let cid = cstr_to_string(chat_id);
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    if let Some(eng) = guard.as_ref() {
        eng.set_chat_pinned(&cid, pinned != 0);
        0
    } else {
        -2
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_command(
    action: *const c_char,
    payload_json: *const c_char,
) -> c_int {
    let act = cstr_to_string(action);
    let raw = cstr_to_string(payload_json);
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return -1,
    };
    let Some(eng) = guard.as_ref() else {
        return -2;
    };
    let str_field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let u64_field = |k: &str| {
        v.get(k)
            .and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse::<u64>().ok())))
            .unwrap_or(0)
    };
    let bool_field = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    let str_vec_field = |k: &str| -> Vec<String> {
        v.get(k)
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };

    match act.as_str() {
        "send_rich_message" => {
            let cid = str_field("chat_id");
            if cid.is_empty() {
                return -3;
            }
            eng.send_rich_message(cid, raw);
            0
        }
        "edit_message" => {
            eng.edit_message(str_field("chat_id"), u64_field("token"), str_field("text"));
            0
        }
        "delete_message" => {
            let silent = v.get("silent").and_then(|x| x.as_bool()).unwrap_or(true);
            eng.delete_message(
                str_field("chat_id"),
                u64_field("token"),
                bool_field("for_everyone"),
                silent,
            );
            0
        }
        "forward_message" => {
            eng.forward_message(u64_field("from_token"), str_field("target_chat_id"));
            0
        }
        "toggle_reaction" => {
            eng.toggle_reaction(u64_field("token"), str_field("emoji"));
            0
        }
        "pin_message" => {
            eng.pin_message(str_field("chat_id"), u64_field("token"), bool_field("pinned"));
            0
        }
        "toggle_note_checked" => {
            eng.toggle_note_checked(u64_field("token"));
            0
        }
        "vote_poll" => {
            eng.vote_poll(u64_field("token"), u64_field("option_index") as usize);
            0
        }
        "send_bot_action" => {
            eng.send_bot_action(str_field("chat_id"), str_field("payload"));
            0
        }
        "request_last_online" => {
            eng.request_last_online(str_vec_field("phones"));
            0
        }
        "create_group" => {
            eng.create_group(str_field("name"), str_vec_field("members"));
            0
        }
        "group_add_members" => {
            eng.group_add_members(u64_field("group_id"), str_vec_field("members"));
            0
        }
        "group_remove_members" => {
            eng.group_remove_members(u64_field("group_id"), str_vec_field("members"));
            0
        }
        "group_leave" => {
            eng.group_leave(u64_field("group_id"));
            0
        }
        "group_rename" => {
            eng.group_rename(u64_field("group_id"), str_field("name"));
            0
        }
        "set_chat_archived" => {
            eng.set_chat_archived(&str_field("chat_id"), bool_field("archived"));
            0
        }
        "clear_chat_history" => {
            eng.clear_chat_history(&str_field("chat_id"));
            0
        }
        "delete_chat" => {
            eng.delete_chat(&str_field("chat_id"));
            0
        }
        "add_contact" => {
            eng.add_contact(str_field("phone"), str_field("name"));
            0
        }
        "rename_contact" => {
            eng.rename_contact(&str_field("id"), &str_field("name"));
            0
        }
        "set_contact_blocked" => {
            eng.set_contact_blocked(str_field("id"), bool_field("blocked"));
            0
        }
        "set_privacy_prefs" => {
            let keep_deleted = v
                .get("keep_deleted")
                .and_then(|x| x.as_bool())
                .unwrap_or(true);
            let keep_edit_history = v
                .get("keep_edit_history")
                .and_then(|x| x.as_bool())
                .unwrap_or(true);
            let hide_typing = v
                .get("hide_typing")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            let hide_read_receipts = v
                .get("hide_read_receipts")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            eng.set_privacy_prefs(
                keep_deleted,
                keep_edit_history,
                hide_typing,
                hide_read_receipts,
            );
            0
        }
        _ => -4,
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_query(
    action: *const c_char,
    payload_json: *const c_char,
) -> *mut c_char {
    let act = cstr_to_string(action);
    let raw = cstr_to_string(payload_json);
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
    let guard = match engine_slot().lock() {
        Ok(g) => g,
        Err(_) => return std::ptr::null_mut(),
    };
    let Some(eng) = guard.as_ref() else {
        return to_c_json(&Vec::<()>::new());
    };
    match act.as_str() {
        "search_all_messages" => {
            let q = v.get("query").and_then(|x| x.as_str()).unwrap_or("");
            let limit = v.get("limit").and_then(|x| x.as_i64()).unwrap_or(100);
            to_c_json(&eng.search_all_messages(q, limit.clamp(1, 200)))
        }
        _ => to_c_json(&Vec::<()>::new()),
    }
}

#[no_mangle]
pub unsafe extern "C" fn vitter_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}
