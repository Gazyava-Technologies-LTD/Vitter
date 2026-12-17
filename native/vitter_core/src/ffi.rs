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
pub unsafe extern "C" fn vitter_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}
