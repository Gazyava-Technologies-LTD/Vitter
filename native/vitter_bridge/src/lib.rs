use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;

// ---------------------------------------------------------------------------
// Qt 6.11.x ImageFormat Plugin Metadata (CBOR)
// Interface: org.qt-project.Qt.QImageIOHandlerFactoryInterface
// Loaded automatically by Qt6 during application startup without modifying Viber.exe.
// ---------------------------------------------------------------------------

#[used]
#[no_mangle]
#[cfg_attr(target_os = "windows", link_section = ".qtmetad")]
#[cfg_attr(target_os = "linux", link_section = ".qtmetadata")]
#[cfg_attr(target_os = "macos", link_section = "__DATA,qtmetadata")]
pub static QT_PLUGIN_METADATA_BLOB: [u8; 16 + 95] = *b"\
QTMETADATA !\x01\x06\x0b\x01\
\xbf\
\x02\x78\x31org.qt-project.Qt.QImageIOHandlerFactoryInterface\
\x03\x72VitterBridgePlugin\
\x04\xa1\x64Keys\x81\x6cvitterbridge\
\xff";

#[repr(C)]
pub struct QPluginMetaData {
    pub data: *const u8,
    pub size: usize,
}

#[no_mangle]
pub extern "C" fn qt_plugin_query_metadata_v2() -> QPluginMetaData {
    QPluginMetaData {
        data: unsafe { QT_PLUGIN_METADATA_BLOB.as_ptr().add(16) },
        size: QT_PLUGIN_METADATA_BLOB.len() - 16,
    }
}

static STARTED: AtomicBool = AtomicBool::new(false);

fn is_viber_main_process() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name == "viber.exe" || name == "viber"
}

#[no_mangle]
pub extern "C" fn qt_plugin_instance() -> *mut c_void {
    if is_viber_main_process() && !STARTED.swap(true, Ordering::SeqCst) {
        log_line("[vitter_bridge] qt_plugin_instance() invoked in Viber main process");
        start_bridge_server();
    }
    std::ptr::null_mut()
}

// ---------------------------------------------------------------------------
// Logging
// ---------------------------------------------------------------------------

fn log_line(msg: &str) {
    if let Ok(path) = std::env::var("VITTER_BRIDGE_LOG") {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{msg}");
            return;
        }
    }
    eprintln!("{msg}");
}

// ---------------------------------------------------------------------------
// Qt6 Dynamic Symbol Binding (Windows MSVC x64 ABI)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_dl {
    use std::ffi::{c_char, c_void};

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleA(lpModuleName: *const c_char) -> *mut c_void;
        fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
    }

    pub unsafe fn get_sym(module: &str, symbol: &str) -> Option<*mut c_void> {
        let m = std::ffi::CString::new(module).ok()?;
        let s = std::ffi::CString::new(symbol).ok()?;
        let h = GetModuleHandleA(m.as_ptr());
        if h.is_null() {
            return None;
        }
        let p = GetProcAddress(h, s.as_ptr());
        if p.is_null() {
            None
        } else {
            Some(p)
        }
    }
}

#[cfg(not(windows))]
fn qt_api() -> Option<&'static QtApi> {
    QT_API
        .get_or_init(|| unsafe {
            let load = |sym: &str| -> Option<*mut c_void> {
                let res = unix_dl::get_sym(sym);
                if res.is_none() {
                    log_line(&format!("[vitter_bridge] missing Itanium symbol {sym}"));
                }
                res
            };

            Some(QtApi {
                qcoreapp_instance: std::mem::transmute(load("_ZN16QCoreApplication4selfE").or_else(
                    || load("_ZN16QCoreApplication8instanceEv"),
                )?),
                qmetaobject_classname: std::mem::transmute(load("_ZNK11QMetaObject9classNameEv")?),
                qmetaobject_property_count: std::mem::transmute(load(
                    "_ZNK11QMetaObject13propertyCountEv",
                )?),
                qmetaobject_property: std::mem::transmute(load("_ZNK11QMetaObject8propertyEi")?),
                qmetaproperty_name: std::mem::transmute(load("_ZNK13QMetaProperty4nameEv")?),
                qstring_from_utf8: std::mem::transmute(load("_ZN7QString8fromUtf8EPKcx").or_else(
                    || load("_ZN7QString8fromUtf8EPKcl"),
                )?),
                qstring_dtor: std::mem::transmute(load("_ZN7QStringD1Ev")?),
                qvariant_tostring: std::mem::transmute(load("_ZNK8QVariant8toStringEv")?),
                qvariant_dtor: std::mem::transmute(load("_ZN8QVariantD1Ev")?),
                qtimer_singleshot: std::mem::transmute(load(
                    "_ZN6QTimer14singleShotImplEiN2Qt9TimerTypeEPK7QObjectPN9QtPrivate15QSlotObjectBaseE",
                )?),
                qguiapp_toplevel_windows: std::mem::transmute(load(
                    "_ZN15QGuiApplication15topLevelWindowsEv",
                )?),
                qwindow_set_visible: std::mem::transmute(load("_ZN7QWindow10setVisibleEb")?),
                qwindow_hide: std::mem::transmute(load("_ZN7QWindow4hideEv")?),
                qwindow_title: std::mem::transmute(load("_ZNK7QWindow5titleEv")?),
                qml_engine_for_obj: std::mem::transmute(load("_Z9qmlEnginePK7QObject")?),
                qml_context_for_obj: std::mem::transmute(load("_Z10qmlContextPK7QObject")?),
                qqmlengine_root_context: std::mem::transmute(load(
                    "_ZNK10QQmlEngine11rootContextEv",
                )?),
                qqmlexpression_ctor: std::mem::transmute(load(
                    "_ZN14QQmlExpressionC1EP11QQmlContextP7QObjectRK7QStringS3_",
                )?),
                qqmlexpression_evaluate: std::mem::transmute(load(
                    "_ZN14QQmlExpression8evaluateEPb",
                )?),
                qqmlexpression_has_error: std::mem::transmute(load(
                    "_ZNK14QQmlExpression8hasErrorEv",
                )?),
                qqmlexpression_dtor: std::mem::transmute(load("_ZN14QQmlExpressionD1Ev")?),
                qjsengine_evaluate: std::mem::transmute(load(
                    "_ZN9QJSEngine8evaluateERK7QStringS2_iP5QListIS0_E",
                )?),
                qjsvalue_tostring: std::mem::transmute(load("_ZNK8QJSValue8toStringEv")?),
                qjsvalue_dtor: std::mem::transmute(load("_ZN8QJSValueD1Ev")?),
            })
        })
        .as_ref()
}

#[repr(C)]
struct QListRaw {
    d: *mut c_void,
    ptr: *mut *mut c_void,
    size: isize,
}

#[repr(C)]
struct QStringRaw {
    d: *mut c_void,
    ptr: *const u16,
    size: isize,
}

#[repr(C)]
struct QJSValueRaw {
    d: u64,
    _pad: u64,
}

#[repr(C)]
struct QVariantRaw {
    // Qt6 QVariant is 32 bytes (24 bytes data + 8 bytes packedType)
    bytes: [u64; 4],
}

#[repr(C)]
struct QMetaPropertyRaw {
    mobj: *const c_void,
    handle: u32,
    idx: c_int,
}

#[repr(C)]
struct QQmlExpressionRaw {
    // QObject is 16 bytes (vptr + QScopedPointer<QObjectData>); allocate 64 bytes for safety
    bytes: [u64; 8],
}

#[repr(C)]
struct QSlotObjectBase {
    m_ref: AtomicI32,
    _pad: i32,
    m_impl: extern "C" fn(c_int, *mut QSlotObjectBase, *mut c_void, *mut *mut c_void, *mut bool),
}

struct QtApi {
    qcoreapp_instance: unsafe extern "C" fn() -> *mut c_void,
    qmetaobject_classname: unsafe extern "C" fn(*const c_void) -> *const c_char,
    qmetaobject_property_count: unsafe extern "C" fn(*const c_void) -> c_int,
    qmetaobject_property: unsafe extern "C" fn(*const c_void, *mut QMetaPropertyRaw, c_int) -> *mut QMetaPropertyRaw,
    qmetaproperty_name: unsafe extern "C" fn(*const QMetaPropertyRaw) -> *const c_char,
    qstring_from_utf8: unsafe extern "C" fn(*mut QStringRaw, *const c_char, isize) -> *mut QStringRaw,
    qstring_dtor: unsafe extern "C" fn(*mut QStringRaw),
    qvariant_tostring: unsafe extern "C" fn(*const QVariantRaw, *mut QStringRaw) -> *mut QStringRaw,
    qvariant_dtor: unsafe extern "C" fn(*mut QVariantRaw),
    qtimer_singleshot: unsafe extern "C" fn(c_int, c_int, *const c_void, *mut QSlotObjectBase),
    qguiapp_toplevel_windows: unsafe extern "C" fn(*mut QListRaw) -> *mut QListRaw,
    qwindow_set_visible: unsafe extern "C" fn(*mut c_void, bool),
    qwindow_hide: unsafe extern "C" fn(*mut c_void),
    qwindow_title: unsafe extern "C" fn(*const c_void, *mut QStringRaw) -> *mut QStringRaw,
    qml_engine_for_obj: unsafe extern "C" fn(*const c_void) -> *mut c_void,
    qml_context_for_obj: unsafe extern "C" fn(*const c_void) -> *mut c_void,
    qqmlengine_root_context: unsafe extern "C" fn(*const c_void) -> *mut c_void,
    qqmlexpression_ctor: unsafe extern "C" fn(
        *mut QQmlExpressionRaw,
        *mut c_void,
        *mut c_void,
        *const QStringRaw,
        *mut c_void,
    ) -> *mut QQmlExpressionRaw,
    qqmlexpression_evaluate:
        unsafe extern "C" fn(*mut QQmlExpressionRaw, *mut QVariantRaw, *mut bool) -> *mut QVariantRaw,
    qqmlexpression_has_error: unsafe extern "C" fn(*const QQmlExpressionRaw) -> bool,
    qqmlexpression_dtor: unsafe extern "C" fn(*mut QQmlExpressionRaw),
    qjsengine_evaluate: unsafe extern "C" fn(
        *mut c_void,
        *mut QJSValueRaw,
        *const QStringRaw,
        *const QStringRaw,
        c_int,
        *mut c_void,
    ) -> *mut QJSValueRaw,
    qjsvalue_tostring: unsafe extern "C" fn(*const QJSValueRaw, *mut QStringRaw) -> *mut QStringRaw,
    qjsvalue_dtor: unsafe extern "C" fn(*mut QJSValueRaw),
}

unsafe impl Send for QtApi {}
unsafe impl Sync for QtApi {}

static QT_API: OnceLock<Option<QtApi>> = OnceLock::new();

#[cfg(windows)]
fn qt_api() -> Option<&'static QtApi> {
    QT_API
        .get_or_init(|| unsafe {
            let load = |dll: &str, sym: &str| -> Option<*mut c_void> {
                let res = win_dl::get_sym(dll, sym);
                if res.is_none() {
                    log_line(&format!("[vitter_bridge] missing symbol {dll}!{sym}"));
                }
                res
            };

            Some(QtApi {
                qcoreapp_instance: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?instance@QCoreApplication@@SAPEAV1@XZ",
                )?),
                qmetaobject_classname: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?className@QMetaObject@@QEBAPEBDXZ",
                )?),
                qmetaobject_property_count: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?propertyCount@QMetaObject@@QEBAHXZ",
                )?),
                qmetaobject_property: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?property@QMetaObject@@QEBA?AVQMetaProperty@@H@Z",
                )?),
                qmetaproperty_name: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?name@QMetaProperty@@QEBAPEBDXZ",
                )?),
                qstring_from_utf8: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?fromUtf8@QString@@SA?AV1@PEBD_J@Z",
                )?),
                qstring_dtor: std::mem::transmute(load("Qt6Core.dll", "??1QString@@QEAA@XZ")?),
                qvariant_tostring: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?toString@QVariant@@QEBA?AVQString@@XZ",
                )?),
                qvariant_dtor: std::mem::transmute(load("Qt6Core.dll", "??1QVariant@@QEAA@XZ")?),
                qtimer_singleshot: std::mem::transmute(load(
                    "Qt6Core.dll",
                    "?singleShotImpl@QTimer@@CAXHW4TimerType@Qt@@PEBVQObject@@PEAVQSlotObjectBase@QtPrivate@@@Z",
                )?),
                qguiapp_toplevel_windows: std::mem::transmute(load(
                    "Qt6Gui.dll",
                    "?topLevelWindows@QGuiApplication@@SA?AV?$QList@PEAVQWindow@@@@XZ",
                )?),
                qwindow_set_visible: std::mem::transmute(load(
                    "Qt6Gui.dll",
                    "?setVisible@QWindow@@QEAAX_N@Z",
                )?),
                qwindow_hide: std::mem::transmute(load("Qt6Gui.dll", "?hide@QWindow@@QEAAXXZ")?),
                qwindow_title: std::mem::transmute(load(
                    "Qt6Gui.dll",
                    "?title@QWindow@@QEBA?AVQString@@XZ",
                )?),
                qml_engine_for_obj: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?qmlEngine@@YAPEAVQQmlEngine@@PEBVQObject@@@Z",
                )?),
                qml_context_for_obj: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?qmlContext@@YAPEAVQQmlContext@@PEBVQObject@@@Z",
                )?),
                qqmlengine_root_context: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?rootContext@QQmlEngine@@QEBAPEAVQQmlContext@@XZ",
                )?),
                qqmlexpression_ctor: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "??0QQmlExpression@@QEAA@PEAVQQmlContext@@PEAVQObject@@AEBVQString@@1@Z",
                )?),
                qqmlexpression_evaluate: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?evaluate@QQmlExpression@@QEAA?AVQVariant@@PEA_N@Z",
                )?),
                qqmlexpression_has_error: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?hasError@QQmlExpression@@QEBA_NXZ",
                )?),
                qqmlexpression_dtor: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "??1QQmlExpression@@UEAA@XZ",
                )?),
                qjsengine_evaluate: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?evaluate@QJSEngine@@QEAA?AVQJSValue@@AEBVQString@@0HPEAV?$QList@VQString@@@@@Z",
                )?),
                qjsvalue_tostring: std::mem::transmute(load(
                    "Qt6Qml.dll",
                    "?toString@QJSValue@@QEBA?AVQString@@XZ",
                )?),
                qjsvalue_dtor: std::mem::transmute(load("Qt6Qml.dll", "??1QJSValue@@QEAA@XZ")?),
            })
        })
        .as_ref()
}

#[cfg(not(windows))]
mod unix_dl {
    use std::ffi::{c_char, c_void, CString};

    extern "C" {
        fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    const RTLD_LAZY: i32 = 1;
    const RTLD_NOLOAD: i32 = 4;

    pub unsafe fn get_sym(symbol: &str) -> Option<*mut c_void> {
        let s = CString::new(symbol).ok()?;
        // Search in already-loaded global process symbols (RTLD_DEFAULT = null on Linux, -2 on macOS)
        #[cfg(target_os = "macos")]
        let default_handle = (-2isize) as *mut c_void;
        #[cfg(not(target_os = "macos"))]
        let default_handle = std::ptr::null_mut();

        let p = dlsym(default_handle, s.as_ptr());
        if !p.is_null() {
            return Some(p);
        }
        // Fallback: try explicitly loaded Qt6 libraries
        for lib in [
            "libQt6Core.so.6",
            "libQt6Gui.so.6",
            "libQt6Qml.so.6",
            "QtCore.framework/Versions/A/QtCore",
            "QtGui.framework/Versions/A/QtGui",
            "QtQml.framework/Versions/A/QtQml",
        ] {
            if let Ok(c_lib) = CString::new(lib) {
                let h = dlopen(c_lib.as_ptr(), RTLD_LAZY | RTLD_NOLOAD);
                if !h.is_null() {
                    let sym = dlsym(h, s.as_ptr());
                    if !sym.is_null() {
                        return Some(sym);
                    }
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Helpers running ONLY on the Qt main GUI thread
// ---------------------------------------------------------------------------

unsafe fn qobject_meta_object(obj: *const c_void) -> *const c_void {
    if obj.is_null() {
        return std::ptr::null();
    }
    let vtable = *(obj as *const *const usize);
    if vtable.is_null() {
        return std::ptr::null();
    }
    let meta_fn: unsafe extern "C" fn(*const c_void) -> *const c_void = std::mem::transmute(*vtable);
    meta_fn(obj)
}

unsafe fn qobject_class_name(api: &QtApi, obj: *const c_void) -> String {
    let mo = qobject_meta_object(obj);
    if mo.is_null() {
        return String::new();
    }
    let name_ptr = (api.qmetaobject_classname)(mo);
    if name_ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(name_ptr).to_string_lossy().into_owned()
}

unsafe fn qobject_property_names(api: &QtApi, obj: *const c_void) -> Vec<String> {
    let mo = qobject_meta_object(obj);
    if mo.is_null() {
        return Vec::new();
    }
    let count = (api.qmetaobject_property_count)(mo);
    let mut names = Vec::new();
    for i in 0..count {
        let mut prop = QMetaPropertyRaw {
            mobj: std::ptr::null(),
            handle: 0,
            idx: 0,
        };
        (api.qmetaobject_property)(mo, &mut prop, i);
        let p = (api.qmetaproperty_name)(&prop);
        if !p.is_null() {
            names.push(CStr::from_ptr(p).to_string_lossy().into_owned());
        }
    }
    names
}

unsafe fn qstring_to_rust(qs: &QStringRaw) -> String {
    if qs.ptr.is_null() || qs.size <= 0 {
        return String::new();
    }
    let slice = std::slice::from_raw_parts(qs.ptr, qs.size as usize);
    String::from_utf16_lossy(slice)
}

unsafe fn find_primary_window_and_context(api: &QtApi) -> Option<(*mut c_void, *mut c_void, *mut c_void)> {
    let mut wins = QListRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null_mut(),
        size: 0,
    };
    (api.qguiapp_toplevel_windows)(&mut wins);
    if !wins.ptr.is_null() && wins.size > 0 {
        let slice = std::slice::from_raw_parts(wins.ptr, wins.size as usize);
        for &w in slice {
            if w.is_null() {
                continue;
            }
            let eng = (api.qml_engine_for_obj)(w);
            let ctx = (api.qml_context_for_obj)(w);
            if !ctx.is_null() {
                return Some((w, ctx, eng));
            }
            if !eng.is_null() {
                let rctx = (api.qqmlengine_root_context)(eng);
                if !rctx.is_null() {
                    return Some((w, rctx, eng));
                }
            }
        }
    }
    None
}

unsafe fn eval_qml_on_gui_thread(api: &QtApi, code: &str) -> Result<String, String> {
    let (win, ctx, _eng) = find_primary_window_and_context(api)
        .ok_or_else(|| "No QQuickWindow / QQmlContext found".to_string())?;

    let mut expr_qs = QStringRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null(),
        size: 0,
    };
    let c_code = CString::new(code).map_err(|e| e.to_string())?;
    (api.qstring_from_utf8)(&mut expr_qs, c_code.as_ptr(), code.len() as isize);

    let mut expr = QQmlExpressionRaw { bytes: [0; 8] };
    (api.qqmlexpression_ctor)(&mut expr, ctx, win, &expr_qs, std::ptr::null_mut());

    let mut is_undef = false;
    let mut val = QVariantRaw { bytes: [0; 4] };
    (api.qqmlexpression_evaluate)(&mut expr, &mut val, &mut is_undef);
    let has_err = (api.qqmlexpression_has_error)(&expr);

    let mut out_qs = QStringRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null(),
        size: 0,
    };
    (api.qvariant_tostring)(&val, &mut out_qs);
    let result = qstring_to_rust(&out_qs);

    (api.qstring_dtor)(&mut out_qs);
    (api.qvariant_dtor)(&mut val);
    (api.qqmlexpression_dtor)(&mut expr);
    (api.qstring_dtor)(&mut expr_qs);

    if has_err {
        Err(format!("QQmlExpression error (undef={is_undef}): {result}"))
    } else {
        Ok(result)
    }
}

unsafe fn eval_js_on_gui_thread(api: &QtApi, code: &str) -> Result<String, String> {
    let (_win, _ctx, eng) = find_primary_window_and_context(api)
        .ok_or_else(|| "No QQmlEngine found".to_string())?;
    if eng.is_null() {
        return Err("QQmlEngine is null".to_string());
    }

    let mut prog = QStringRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null(),
        size: 0,
    };
    let mut fname = QStringRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null(),
        size: 0,
    };
    let c_code = CString::new(code).map_err(|e| e.to_string())?;
    let c_file = CString::new("vitter_bridge.js").unwrap();
    (api.qstring_from_utf8)(&mut prog, c_code.as_ptr(), code.len() as isize);
    (api.qstring_from_utf8)(&mut fname, c_file.as_ptr(), 16);

    let mut js_val = QJSValueRaw { d: 0, _pad: 0 };
    (api.qjsengine_evaluate)(eng, &mut js_val, &prog, &fname, 1, std::ptr::null_mut());

    let mut out_qs = QStringRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null(),
        size: 0,
    };
    (api.qjsvalue_tostring)(&js_val, &mut out_qs);
    let result = qstring_to_rust(&out_qs);

    (api.qstring_dtor)(&mut out_qs);
    (api.qjsvalue_dtor)(&mut js_val);
    (api.qstring_dtor)(&mut fname);
    (api.qstring_dtor)(&mut prog);

    Ok(result)
}

unsafe fn hide_viber_windows_on_gui_thread(api: &QtApi) -> usize {
    let mut wins = QListRaw {
        d: std::ptr::null_mut(),
        ptr: std::ptr::null_mut(),
        size: 0,
    };
    (api.qguiapp_toplevel_windows)(&mut wins);
    let mut count = 0;
    if !wins.ptr.is_null() && wins.size > 0 {
        let slice = std::slice::from_raw_parts(wins.ptr, wins.size as usize);
        for &w in slice {
            if !w.is_null() {
                (api.qwindow_hide)(w);
                (api.qwindow_set_visible)(w, false);
                count += 1;
            }
        }
    }
    count
}

// ---------------------------------------------------------------------------
// Dispatch work onto Qt's main GUI thread via QTimer::singleShotImpl
// ---------------------------------------------------------------------------

struct GuiTask {
    work: Box<dyn FnOnce(&QtApi) -> String + Send>,
    done: Arc<(Mutex<Option<String>>, Condvar)>,
}

static TASK_QUEUE: OnceLock<Mutex<VecDeque<GuiTask>>> = OnceLock::new();

fn queue() -> &'static Mutex<VecDeque<GuiTask>> {
    TASK_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

extern "C" fn slot_impl(
    which: c_int,
    this_: *mut QSlotObjectBase,
    _receiver: *mut c_void,
    _args: *mut *mut c_void,
    _ret: *mut bool,
) {
    match which {
        0 => unsafe {
            drop(Box::from_raw(this_));
        },
        1 => {
            if let Some(api) = qt_api() {
                while let Some(task) = { queue().lock().unwrap().pop_front() } {
                    let res = (task.work)(api);
                    let (lock, cvar) = &*task.done;
                    *lock.lock().unwrap() = Some(res);
                    cvar.notify_all();
                }
            }
        }
        _ => {}
    }
}

fn run_on_gui_thread<F>(f: F) -> Result<String, String>
where
    F: FnOnce(&QtApi) -> String + Send + 'static,
{
    let api = qt_api().ok_or_else(|| "Qt6 API not resolved".to_string())?;
    let app = unsafe { (api.qcoreapp_instance)() };
    if app.is_null() {
        return Err("QCoreApplication::instance() is null".to_string());
    }

    let done = Arc::new((Mutex::new(None), Condvar::new()));
    {
        queue().lock().unwrap().push_back(GuiTask {
            work: Box::new(f),
            done: Arc::clone(&done),
        });
    }

    let slot = Box::into_raw(Box::new(QSlotObjectBase {
        m_ref: AtomicI32::new(1),
        _pad: 0,
        m_impl: slot_impl,
    }));

    unsafe {
        (api.qtimer_singleshot)(0, 1, app, slot);
    }

    let (lock, cvar) = &*done;
    let mut guard = lock.lock().unwrap();
    while guard.is_none() {
        guard = cvar.wait(guard).unwrap();
    }
    Ok(guard.take().unwrap())
}

// ---------------------------------------------------------------------------
// Local JSON-RPC TCP server (127.0.0.1:<VITTER_BRIDGE_PORT>)
// ---------------------------------------------------------------------------

#[derive(serde::Deserialize)]
struct RpcRequest {
    id: serde_json::Value,
    method: String,
    #[serde(default)]
    params: serde_json::Value,
}

fn handle_request(req: RpcRequest) -> serde_json::Value {
    let result: Result<serde_json::Value, String> = match req.method.as_str() {
        "ping" => Ok(serde_json::json!({ "pong": true, "bridge": "vitter_bridge" })),
        "inspect_windows" => run_on_gui_thread(|api| unsafe {
            let mut wins = QListRaw {
                d: std::ptr::null_mut(),
                ptr: std::ptr::null_mut(),
                size: 0,
            };
            (api.qguiapp_toplevel_windows)(&mut wins);
            let mut out = Vec::new();
            if !wins.ptr.is_null() && wins.size > 0 {
                let slice = std::slice::from_raw_parts(wins.ptr, wins.size as usize);
                for &w in slice {
                    let mut title_qs = QStringRaw {
                        d: std::ptr::null_mut(),
                        ptr: std::ptr::null(),
                        size: 0,
                    };
                    (api.qwindow_title)(w, &mut title_qs);
                    let title = qstring_to_rust(&title_qs);
                    (api.qstring_dtor)(&mut title_qs);

                    let eng = (api.qml_engine_for_obj)(w);
                    let ctx = (api.qml_context_for_obj)(w);
                    let props = qobject_property_names(api, w);
                    out.push(serde_json::json!({
                        "class": qobject_class_name(api, w),
                        "title": title,
                        "has_engine": !eng.is_null(),
                        "has_context": !ctx.is_null(),
                        "properties": props,
                    }));
                }
            }
            serde_json::json!({ "windows": out }).to_string()
        })
        .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())),
        "hide_windows" => run_on_gui_thread(|api| unsafe {
            let hidden = hide_viber_windows_on_gui_thread(api);
            serde_json::json!({ "hidden": hidden }).to_string()
        })
        .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())),
        "eval_qml" => {
            let code = req
                .params
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            run_on_gui_thread(move |api| unsafe {
                match eval_qml_on_gui_thread(api, &code) {
                    Ok(out) => serde_json::json!({ "ok": true, "result": out }).to_string(),
                    Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
                }
            })
            .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        }
        "eval_js" => {
            let code = req
                .params
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            run_on_gui_thread(move |api| unsafe {
                match eval_js_on_gui_thread(api, &code) {
                    Ok(out) => serde_json::json!({ "ok": true, "result": out }).to_string(),
                    Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
                }
            })
            .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        }
        other => Err(format!("unknown method: {other}")),
    };

    match result {
        Ok(val) => serde_json::json!({ "id": req.id, "result": val }),
        Err(err) => serde_json::json!({ "id": req.id, "error": err }),
    }
}

fn handle_client(stream: TcpStream) {
    let Ok(write_stream) = stream.try_clone() else {
        return;
    };
    let mut writer = write_stream;
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<RpcRequest>(&line) {
            Ok(req) => handle_request(req),
            Err(e) => serde_json::json!({ "id": null, "error": format!("bad json: {e}") }),
        };
        if writeln!(writer, "{}", resp).is_err() {
            break;
        }
        let _ = writer.flush();
    }
}

fn start_bridge_server() {
    thread::spawn(|| {
        let port: u16 = std::env::var("VITTER_BRIDGE_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(45719);

        let listener = match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => l,
            Err(e) => {
                log_line(&format!("[vitter_bridge] bind failed on 127.0.0.1:{port}: {e}"));
                return;
            }
        };
        log_line(&format!("[vitter_bridge] listening on 127.0.0.1:{port}"));

        for stream in listener.incoming().flatten() {
            thread::spawn(move || handle_client(stream));
        }
    });
}
