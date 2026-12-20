//! C ABI exports for Flutter `dart:ffi` across Windows, macOS, and Linux.
//!
//! Safety invariants:
//! - Every `extern "C"` entrypoint is wrapped in `std::panic::catch_unwind` so a Rust panic
//!   never unwinds across the C ABI boundary.
//! - The global engine slot uses `RwLock<Option<Arc<VitterEngine>>>` with poison recovery and
//!   clones the `Arc` before executing work, so concurrent calls (`vitter_poll_event`, queries,
//!   commands) do not serialize on a single global mutex.
//! - Every heap C string allocated by `to_c_json` is tracked in `LIVE_CSTRINGS`; double-free
//!   or invalid pointer calls to `vitter_free_string` are safely ignored instead of causing UB.
//! - `vitter_command` validates required JSON fields instead of silently defaulting to token `0`.

use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use crate::engine::VitterEngine;

static ENGINE: OnceLock<RwLock<Option<Arc<VitterEngine>>>> = OnceLock::new();
static LIVE_CSTRINGS: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn engine_slot() -> &'static RwLock<Option<Arc<VitterEngine>>> {
    ENGINE.get_or_init(|| RwLock::new(None))
}

fn live_cstrings() -> &'static Mutex<HashSet<usize>> {
    LIVE_CSTRINGS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn get_engine() -> Option<Arc<VitterEngine>> {
    let guard = engine_slot().read().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().map(Arc::clone)
}

fn guard_int<F: FnOnce() -> c_int>(f: F) -> c_int {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(-99)
}

fn guard_ptr<F: FnOnce() -> *mut c_char>(f: F) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(std::ptr::null_mut())
}

fn guard_void<F: FnOnce()>(f: F) {
    let _ = catch_unwind(AssertUnwindSafe(f));
}

unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

fn to_c_json<T: serde::Serialize>(val: &T) -> *mut c_char {
    let json = serde_json::to_string(val).unwrap_or_else(|_| "null".to_string());
    let ptr = CString::new(json)
        .unwrap_or_else(|_| CString::new("null").unwrap())
        .into_raw();
    live_cstrings()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(ptr as usize);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn vitter_init(data_dir: *const c_char) -> c_int {
    guard_int(|| {
        let dir = cstr_to_string(data_dir);
        if dir.is_empty() {
            return -1;
        }
        let mut guard = engine_slot().write().unwrap_or_else(|e| e.into_inner());
        if guard.is_some() {
            return 0;
        }
        match VitterEngine::start(PathBuf::from(dir)) {
            Ok(eng) => {
                *guard = Some(Arc::new(eng));
                0
            }
            Err(_) => -3,
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_start_qr_login() -> c_int {
    guard_int(|| {
        if let Some(eng) = get_engine() {
            eng.start_qr_login();
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_poll_event() -> *mut c_char {
    guard_ptr(|| {
        if let Some(eng) = get_engine() {
            if let Some(ev) = eng.poll_event() {
                return to_c_json(&ev);
            }
        }
        std::ptr::null_mut()
    })
}

#[no_mangle]
pub extern "C" fn vitter_get_status() -> *mut c_char {
    guard_ptr(|| {
        if let Some(eng) = get_engine() {
            to_c_json(&eng.get_status())
        } else {
            std::ptr::null_mut()
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_get_chats() -> *mut c_char {
    guard_ptr(|| {
        if let Some(eng) = get_engine() {
            to_c_json(&eng.list_chats())
        } else {
            to_c_json(&Vec::<()>::new())
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_get_messages(
    chat_id: *const c_char,
    limit: i64,
    before_timestamp: i64,
) -> *mut c_char {
    guard_ptr(|| {
        let cid = cstr_to_string(chat_id);
        if let Some(eng) = get_engine() {
            let before = if before_timestamp > 0 {
                Some(before_timestamp)
            } else {
                None
            };
            to_c_json(&eng.list_messages(&cid, limit.clamp(1, 200), before))
        } else {
            to_c_json(&Vec::<()>::new())
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_get_participants(chat_id: *const c_char) -> *mut c_char {
    guard_ptr(|| {
        let cid = cstr_to_string(chat_id);
        if let Some(eng) = get_engine() {
            to_c_json(&eng.list_participants(&cid))
        } else {
            to_c_json(&Vec::<()>::new())
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_get_contacts() -> *mut c_char {
    guard_ptr(|| {
        if let Some(eng) = get_engine() {
            to_c_json(&eng.list_contacts())
        } else {
            to_c_json(&Vec::<()>::new())
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_send_message(
    chat_id: *const c_char,
    text: *const c_char,
) -> c_int {
    guard_int(|| {
        let cid = cstr_to_string(chat_id);
        let body = cstr_to_string(text);
        if cid.is_empty() || body.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.send_message(cid, body);
            0
        } else {
            -3
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_send_typing(chat_id: *const c_char, active: c_int) -> c_int {
    guard_int(|| {
        let cid = cstr_to_string(chat_id);
        if cid.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.send_typing(cid, active != 0);
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_request_group_info(group_id: u64) -> c_int {
    guard_int(|| {
        if group_id == 0 {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.request_group_info(group_id);
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_request_users_details(
    user_ids_json: *const c_char,
    input_type: u8,
) -> c_int {
    guard_int(|| {
        let raw = cstr_to_string(user_ids_json);
        let ids: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
        if ids.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.request_users_details(ids, input_type);
            0
        } else {
            -3
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_mark_chat_read(chat_id: *const c_char) -> c_int {
    guard_int(|| {
        let cid = cstr_to_string(chat_id);
        if cid.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.mark_chat_read(cid);
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_download_media(
    download_id: *const c_char,
    bucket: *const c_char,
    is_photo: c_int,
) -> c_int {
    guard_int(|| {
        let dlid = cstr_to_string(download_id);
        let b = cstr_to_string(bucket);
        if dlid.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.download_media(dlid, b, is_photo != 0);
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_sync_all() -> c_int {
    guard_int(|| {
        if let Some(eng) = get_engine() {
            eng.sync_all();
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_logout() -> c_int {
    guard_int(|| {
        if let Some(eng) = get_engine() {
            eng.logout();
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub extern "C" fn vitter_shutdown() -> c_int {
    guard_int(|| {
        let eng = {
            let mut guard = engine_slot().write().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(eng) = eng {
            eng.shutdown();
        }
        0
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_get_chat_media(
    chat_id: *const c_char,
    kind: *const c_char,
    limit: i64,
) -> *mut c_char {
    guard_ptr(|| {
        let cid = cstr_to_string(chat_id);
        let k = cstr_to_string(kind);
        if let Some(eng) = get_engine() {
            to_c_json(&eng.list_chat_media(&cid, &k, limit.clamp(1, 200)))
        } else {
            to_c_json(&Vec::<()>::new())
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_search_messages(
    chat_id: *const c_char,
    query: *const c_char,
    limit: i64,
) -> *mut c_char {
    guard_ptr(|| {
        let cid = cstr_to_string(chat_id);
        let q = cstr_to_string(query);
        if let Some(eng) = get_engine() {
            to_c_json(&eng.search_messages(&cid, &q, limit.clamp(1, 200)))
        } else {
            to_c_json(&Vec::<()>::new())
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_set_chat_muted(chat_id: *const c_char, muted: c_int) -> c_int {
    guard_int(|| {
        let cid = cstr_to_string(chat_id);
        if cid.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.set_chat_muted(&cid, muted != 0);
            0
        } else {
            -2
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_set_chat_pinned(chat_id: *const c_char, pinned: c_int) -> c_int {
    guard_int(|| {
        let cid = cstr_to_string(chat_id);
        if cid.is_empty() {
            return -1;
        }
        if let Some(eng) = get_engine() {
            eng.set_chat_pinned(&cid, pinned != 0);
            0
        } else {
            -2
        }
    })
}

fn parse_req_str(v: &serde_json::Value, key: &str) -> Option<String> {
    let s = v.get(key)?.as_str()?.trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

fn parse_req_u64(v: &serde_json::Value, key: &str) -> Option<u64> {
    let val = v.get(key)?;
    val.as_u64()
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
}

fn parse_req_u64_nonzero(v: &serde_json::Value, key: &str) -> Option<u64> {
    let n = parse_req_u64(v, key)?;
    if n == 0 {
        None
    } else {
        Some(n)
    }
}

fn dispatch_command(eng: &VitterEngine, act: &str, raw: &str, v: &serde_json::Value) -> c_int {
    let str_field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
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

    match act {
        "send_rich_message" => {
            let Some(cid) = parse_req_str(v, "chat_id") else {
                return -3;
            };
            eng.send_rich_message(cid, raw.to_string());
            0
        }
        "edit_message" => {
            let (Some(cid), Some(tok)) = (
                parse_req_str(v, "chat_id"),
                parse_req_u64_nonzero(v, "token"),
            ) else {
                return -3;
            };
            eng.edit_message(cid, tok, str_field("text"));
            0
        }
        "delete_message" => {
            let (Some(cid), Some(tok)) = (
                parse_req_str(v, "chat_id"),
                parse_req_u64_nonzero(v, "token"),
            ) else {
                return -3;
            };
            let silent = v.get("silent").and_then(|x| x.as_bool()).unwrap_or(true);
            eng.delete_message(cid, tok, bool_field("for_everyone"), silent);
            0
        }
        "forward_message" => {
            let (Some(from_tok), Some(target_cid)) = (
                parse_req_u64_nonzero(v, "from_token"),
                parse_req_str(v, "target_chat_id"),
            ) else {
                return -3;
            };
            eng.forward_message(from_tok, target_cid);
            0
        }
        "toggle_reaction" => {
            let (Some(tok), Some(emoji)) = (
                parse_req_u64_nonzero(v, "token"),
                parse_req_str(v, "emoji"),
            ) else {
                return -3;
            };
            eng.toggle_reaction(tok, emoji);
            0
        }
        "pin_message" => {
            let (Some(cid), Some(tok)) = (
                parse_req_str(v, "chat_id"),
                parse_req_u64_nonzero(v, "token"),
            ) else {
                return -3;
            };
            eng.pin_message(cid, tok, bool_field("pinned"));
            0
        }
        "toggle_note_checked" => {
            let Some(tok) = parse_req_u64_nonzero(v, "token") else {
                return -3;
            };
            eng.toggle_note_checked(tok);
            0
        }
        "vote_poll" => {
            let (Some(tok), Some(opt_idx)) = (
                parse_req_u64_nonzero(v, "token"),
                parse_req_u64(v, "option_index"),
            ) else {
                return -3;
            };
            eng.vote_poll(tok, opt_idx as usize);
            0
        }
        "send_bot_action" => {
            let Some(cid) = parse_req_str(v, "chat_id") else {
                return -3;
            };
            eng.send_bot_action(cid, str_field("payload"));
            0
        }
        "request_last_online" => {
            let phones = str_vec_field("phones");
            if phones.is_empty() {
                return -3;
            }
            eng.request_last_online(phones);
            0
        }
        "create_group" => {
            let Some(name) = parse_req_str(v, "name") else {
                return -3;
            };
            eng.create_group(name, str_vec_field("members"));
            0
        }
        "group_add_members" => {
            let Some(gid) = parse_req_u64_nonzero(v, "group_id") else {
                return -3;
            };
            let members = str_vec_field("members");
            if members.is_empty() {
                return -3;
            }
            eng.group_add_members(gid, members);
            0
        }
        "group_remove_members" => {
            let Some(gid) = parse_req_u64_nonzero(v, "group_id") else {
                return -3;
            };
            let members = str_vec_field("members");
            if members.is_empty() {
                return -3;
            }
            eng.group_remove_members(gid, members);
            0
        }
        "group_leave" => {
            let Some(gid) = parse_req_u64_nonzero(v, "group_id") else {
                return -3;
            };
            eng.group_leave(gid);
            0
        }
        "group_rename" => {
            let (Some(gid), Some(name)) = (
                parse_req_u64_nonzero(v, "group_id"),
                parse_req_str(v, "name"),
            ) else {
                return -3;
            };
            eng.group_rename(gid, name);
            0
        }
        "set_chat_archived" => {
            let Some(cid) = parse_req_str(v, "chat_id") else {
                return -3;
            };
            eng.set_chat_archived(&cid, bool_field("archived"));
            0
        }
        "clear_chat_history" => {
            let Some(cid) = parse_req_str(v, "chat_id") else {
                return -3;
            };
            eng.clear_chat_history(&cid);
            0
        }
        "delete_chat" => {
            let Some(cid) = parse_req_str(v, "chat_id") else {
                return -3;
            };
            eng.delete_chat(&cid);
            0
        }
        "add_contact" => {
            let Some(phone) = parse_req_str(v, "phone") else {
                return -3;
            };
            eng.add_contact(phone, str_field("name"));
            0
        }
        "rename_contact" => {
            let (Some(id), Some(name)) = (parse_req_str(v, "id"), parse_req_str(v, "name")) else {
                return -3;
            };
            eng.rename_contact(&id, &name);
            0
        }
        "set_contact_blocked" => {
            let Some(id) = parse_req_str(v, "id") else {
                return -3;
            };
            eng.set_contact_blocked(id, bool_field("blocked"));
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
pub unsafe extern "C" fn vitter_command(
    action: *const c_char,
    payload_json: *const c_char,
) -> c_int {
    guard_int(|| {
        let act = cstr_to_string(action);
        let raw = cstr_to_string(payload_json);
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return -3;
        };
        let Some(eng) = get_engine() else {
            return -2;
        };
        dispatch_command(&eng, act.as_str(), &raw, &v)
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_query(
    action: *const c_char,
    payload_json: *const c_char,
) -> *mut c_char {
    guard_ptr(|| {
        let act = cstr_to_string(action);
        let raw = cstr_to_string(payload_json);
        let v: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
        let Some(eng) = get_engine() else {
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
    })
}

#[no_mangle]
pub unsafe extern "C" fn vitter_free_string(ptr: *mut c_char) {
    guard_void(|| {
        if ptr.is_null() {
            return;
        }
        let owned = live_cstrings()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&(ptr as usize));
        if owned {
            let _ = CString::from_raw(ptr);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_free_string_is_safe_on_double_free_and_unknown_pointer() {
        let ptr = to_c_json(&serde_json::json!({"ok": true}));
        assert!(!ptr.is_null());
        unsafe {
            // First free releases allocation
            vitter_free_string(ptr);
            // Second free (double-free) must be a safe no-op, NOT UB
            vitter_free_string(ptr);
            // Null pointer must be a safe no-op
            vitter_free_string(std::ptr::null_mut());
            // Foreign static pointer must NOT be passed to CString::from_raw
            let foreign = b"static\0".as_ptr() as *mut c_char;
            vitter_free_string(foreign);
        }
    }

    #[test]
    fn ffi_panic_guards_catch_unwinds() {
        assert_eq!(
            guard_int(|| {
                panic!("simulated FFI panic");
            }),
            -99
        );
        assert!(guard_ptr(|| {
            panic!("simulated FFI ptr panic");
        })
        .is_null());
    }

    #[test]
    fn ffi_required_field_validators_reject_typos_and_zero_tokens() {
        let typo = serde_json::json!({"chat_id": "peer:1", "tokn": 12345});
        assert_eq!(parse_req_u64_nonzero(&typo, "token"), None);

        let zero = serde_json::json!({"token": 0});
        assert_eq!(parse_req_u64_nonzero(&zero, "token"), None);

        let valid_str = serde_json::json!({"token": "987654321"});
        assert_eq!(parse_req_u64_nonzero(&valid_str, "token"), Some(987654321));

        let valid_opt = serde_json::json!({"option_index": 0});
        assert_eq!(parse_req_u64(&valid_opt, "option_index"), Some(0));

        let empty_str = serde_json::json!({"chat_id": "   "});
        assert_eq!(parse_req_str(&empty_str, "chat_id"), None);
    }

    #[test]
    fn ffi_poisoned_lock_recovers_instead_of_bricking() {
        let lock = Arc::new(RwLock::new(42u32));
        let lock_clone = Arc::clone(&lock);
        let handle = std::thread::spawn(move || {
            let mut w = lock_clone.write().unwrap();
            *w = 99;
            panic!("intentional poison");
        });
        assert!(handle.join().is_err());
        assert!(lock.is_poisoned());
        // Recovery pattern used across ffi.rs & engine.rs continues working
        let val = *lock.read().unwrap_or_else(|e| e.into_inner());
        assert_eq!(val, 99);
    }
}
