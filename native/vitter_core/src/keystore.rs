//! Authenticated at-rest encryption for Vitter secrets (`e2ee_state.json`, `account.device_key_hex`).
//!
//! Where the 256-bit KEK (Key Encryption Key) lives per platform:
//! - **Windows**: wrapped with Win32 DPAPI (`CryptProtectData` / `CryptUnprotectData`,
//!   `CRYPTPROTECT_UI_FORBIDDEN`, domain entropy `VitterKeystoreV1`) and stored in `vitter.key.dpapi`.
//! - **macOS**: stored in the user's macOS Keychain (`security` CLI via stdin, service
//!   `ltd.gazyava.vitter`), with `0600` keyfile fallback only in headless environments without Keychain.
//! - **Linux**: stored in Freedesktop Secret Service / `libsecret` (`secret-tool` via stdin,
//!   GNOME Keyring / KWallet, service `ltd.gazyava.vitter`), with `0600` keyfile fallback only if
//!   no D-Bus Secret Service daemon is available.
//!
//! Payloads are encrypted with AES-256-GCM and a fresh 96-bit random nonce per write:
//! `b"VIT1" || nonce[12] || aes256_gcm_ciphertext_with_16b_tag`.
//! Files are written atomically (temp file -> `sync_all()` -> `rename()` -> parent dir `fsync` on Unix).

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as B64_STD;
use base64::Engine;
use rand::RngCore;
use thiserror::Error;

pub const ENVELOPE_MAGIC: &[u8; 4] = b"VIT1";
pub const STRING_PREFIX: &str = "enc:v1:";

#[derive(Debug, Error)]
pub enum KeystoreError {
    #[error("keystore I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("OS key protection failed: {0}")]
    OsProtect(String),
    #[error("invalid encrypted envelope")]
    InvalidEnvelope,
    #[error("AES-256-GCM authentication failed (corrupted or wrong user key)")]
    AuthFailed,
    #[error("invalid base64 payload: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("decrypted payload is not valid UTF-8")]
    InvalidUtf8,
}

static MASTER_KEY_CACHE: OnceLock<Mutex<HashMap<PathBuf, [u8; 32]>>> = OnceLock::new();

fn key_cache() -> &'static Mutex<HashMap<PathBuf, [u8; 32]>> {
    MASTER_KEY_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(windows)]
mod dpapi {
    use super::KeystoreError;
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const ENTROPY: &[u8] = b"VitterKeystoreV1";

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, KeystoreError> {
        let mut in_buf = plain.to_vec();
        let mut entropy_buf = ENTROPY.to_vec();
        let in_blob = DataBlob {
            cb_data: in_buf.len() as u32,
            pb_data: in_buf.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy_buf.len() as u32,
            pb_data: entropy_buf.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err(KeystoreError::OsProtect("CryptProtectData failed".into()));
        }
        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data as *mut c_void);
            vec
        };
        Ok(result)
    }

    pub fn unprotect(protected: &[u8]) -> Result<Vec<u8>, KeystoreError> {
        let mut in_buf = protected.to_vec();
        let mut entropy_buf = ENTROPY.to_vec();
        let in_blob = DataBlob {
            cb_data: in_buf.len() as u32,
            pb_data: in_buf.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy_buf.len() as u32,
            pb_data: entropy_buf.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err(KeystoreError::OsProtect(
                "CryptUnprotectData failed".into(),
            ));
        }
        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data as *mut c_void);
            vec
        };
        Ok(result)
    }
}

/// Atomically writes `data` to `path` via a temporary file + `sync_all` + `rename`,
/// applying `0600` permissions on Unix.
pub fn write_file_atomic(path: &Path, data: &[u8]) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let rand_suffix: u32 = rand::random();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vitter");
    let tmp_path = path.with_file_name(format!(
        ".{file_name}.tmp.{}.{rand_suffix:08x}",
        std::process::id()
    ));

    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut f = opts.open(&tmp_path)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
    }

    if let Err(e) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }

    // Ensure the directory entry update is durable across power loss on POSIX filesystems.
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        if let Ok(dir_handle) = std::fs::File::open(parent) {
            let _ = dir_handle.sync_all();
        }
    }

    Ok(())
}

/// Restricts file permissions to owner-only (`0600`) on Unix. No-op on Windows.
pub fn restrict_file_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[cfg(not(windows))]
mod unix_keyring {
    use super::KeystoreError;
    use crate::crypto::sha256;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};

    const SERVICE: &str = "ltd.gazyava.vitter";

    fn account_id_for_dir(data_dir: &Path) -> String {
        let canon = std::fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
        hex::encode(sha256(canon.to_string_lossy().as_bytes()))
    }

    #[cfg(target_os = "macos")]
    pub fn load_key(data_dir: &Path) -> Option<[u8; 32]> {
        let acct = account_id_for_dir(data_dir);
        let out = Command::new("/usr/bin/security")
            .args(["find-generic-password", "-s", SERVICE, "-a", &acct, "-w"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let hex_s = String::from_utf8(out.stdout).ok()?;
        let bytes = hex::decode(hex_s.trim()).ok()?;
        if bytes.len() != 32 {
            return None;
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Some(key)
    }

    #[cfg(target_os = "macos")]
    pub fn store_key(data_dir: &Path, key: &[u8; 32]) -> Result<(), KeystoreError> {
        let acct = account_id_for_dir(data_dir);
        let hex_key = hex::encode(key);
        // Feed command via stdin (`security -i`) so the secret never appears in process argv.
        let mut child = Command::new("/usr/bin/security")
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| KeystoreError::OsProtect(format!("macOS security spawn failed: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            let cmd = format!(
                "add-generic-password -U -s {SERVICE} -a {acct} -w {hex_key}\n"
            );
            stdin.write_all(cmd.as_bytes()).map_err(KeystoreError::Io)?;
        }
        let status = child.wait().map_err(KeystoreError::Io)?;
        if status.success() {
            Ok(())
        } else {
            Err(KeystoreError::OsProtect(
                "macOS Keychain add-generic-password failed".into(),
            ))
        }
    }

    #[cfg(target_os = "linux")]
    fn parse_hex_key_output(out: &std::process::Output) -> Option<[u8; 32]> {
        if !out.status.success() {
            return None;
        }
        let hex_s = String::from_utf8(out.stdout.clone()).ok()?;
        let bytes = hex::decode(hex_s.trim()).ok()?;
        if bytes.len() != 32 {
            return None;
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Some(key)
    }

    #[cfg(target_os = "linux")]
    pub fn load_key(data_dir: &Path) -> Option<[u8; 32]> {
        let acct = account_id_for_dir(data_dir);
        // 1. Freedesktop Secret Service (GNOME Keyring & KDE KWallet Secret Service API)
        if let Ok(out) = Command::new("secret-tool")
            .args(["lookup", "service", SERVICE, "account", &acct])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        {
            if let Some(key) = parse_hex_key_output(&out) {
                return Some(key);
            }
        }
        // 2. Native KDE Plasma KWallet CLI fallback when secret-tool is not installed
        if let Ok(out) = Command::new("kwallet-query")
            .args(["-r", &acct, "-f", "Vitter", "kdewallet"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        {
            if let Some(key) = parse_hex_key_output(&out) {
                return Some(key);
            }
        }
        None
    }

    #[cfg(target_os = "linux")]
    pub fn store_key(data_dir: &Path, key: &[u8; 32]) -> Result<(), KeystoreError> {
        let acct = account_id_for_dir(data_dir);
        let hex_key = hex::encode(key);
        // 1. Try secret-tool (reads secret from stdin, never argv)
        if let Ok(mut child) = Command::new("secret-tool")
            .args([
                "store",
                "--label=Vitter Master Key",
                "service",
                SERVICE,
                "account",
                &acct,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(hex_key.as_bytes());
            }
            if let Ok(status) = child.wait() {
                if status.success() {
                    return Ok(());
                }
            }
        }
        // 2. Native KDE Plasma KWallet CLI fallback (reads secret from stdin)
        if let Ok(mut child) = Command::new("kwallet-query")
            .args(["-w", &acct, "-f", "Vitter", "kdewallet"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(hex_key.as_bytes());
            }
            if let Ok(status) = child.wait() {
                if status.success() {
                    return Ok(());
                }
            }
        }
        Err(KeystoreError::OsProtect(
            "neither secret-tool nor kwallet-query succeeded".into(),
        ))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    pub fn load_key(_data_dir: &Path) -> Option<[u8; 32]> {
        None
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    pub fn store_key(_data_dir: &Path, _key: &[u8; 32]) -> Result<(), KeystoreError> {
        Err(KeystoreError::OsProtect("no OS keyring on target".into()))
    }
}

fn master_key_path(data_dir: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        data_dir.join("vitter.key.dpapi")
    }
    #[cfg(not(windows))]
    {
        data_dir.join("vitter.key")
    }
}

fn load_or_create_master_key(data_dir: &Path) -> Result<[u8; 32], KeystoreError> {
    let dir_key = data_dir.to_path_buf();
    {
        let cache = key_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&k) = cache.get(&dir_key) {
            return Ok(k);
        }
    }

    std::fs::create_dir_all(data_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(data_dir, std::fs::Permissions::from_mode(0o700));
    }

    let key_path = master_key_path(data_dir);
    let key = {
        #[cfg(windows)]
        {
            if key_path.exists() {
                let raw = std::fs::read(&key_path)?;
                let plain = dpapi::unprotect(&raw)?;
                if plain.len() != 32 {
                    return Err(KeystoreError::InvalidEnvelope);
                }
                let mut out = [0u8; 32];
                out.copy_from_slice(&plain);
                out
            } else {
                let mut new_key = [0u8; 32];
                rand::thread_rng().fill_bytes(&mut new_key);
                let to_store = dpapi::protect(&new_key)?;
                write_file_atomic(&key_path, &to_store)?;
                new_key
            }
        }
        #[cfg(not(windows))]
        {
            if let Some(k) = unix_keyring::load_key(data_dir) {
                k
            } else if key_path.exists() {
                let raw = std::fs::read(&key_path)?;
                if raw.len() != 32 {
                    return Err(KeystoreError::InvalidEnvelope);
                }
                let mut out = [0u8; 32];
                out.copy_from_slice(&raw);
                // Migrate legacy file-stored KEK into OS keyring if now available.
                if unix_keyring::store_key(data_dir, &out).is_ok() {
                    let _ = std::fs::remove_file(&key_path);
                }
                out
            } else {
                let mut new_key = [0u8; 32];
                rand::thread_rng().fill_bytes(&mut new_key);
                if unix_keyring::store_key(data_dir, &new_key).is_err() {
                    // Headless fallback (no Keychain / Secret Service daemon running):
                    // store 0600 keyfile in 0700 data_dir.
                    write_file_atomic(&key_path, &new_key)?;
                }
                new_key
            }
        }
    };

    let mut cache = key_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.insert(dir_key, key);
    Ok(key)
}

/// Returns `true` if `data` starts with the authenticated Vitter envelope magic (`VIT1`).
pub fn is_sealed_envelope(data: &[u8]) -> bool {
    data.len() >= ENVELOPE_MAGIC.len() + 12 + 16 && &data[..4] == ENVELOPE_MAGIC
}

/// Encrypts `plaintext` with the per-`data_dir` master key into a `VIT1` AES-256-GCM envelope.
pub fn seal_bytes(data_dir: &Path, plaintext: &[u8]) -> Result<Vec<u8>, KeystoreError> {
    let key = load_or_create_master_key(data_dir)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| KeystoreError::InvalidEnvelope)?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext)
        .map_err(|_| KeystoreError::AuthFailed)?;

    let mut out = Vec::with_capacity(4 + 12 + ct.len());
    out.extend_from_slice(ENVELOPE_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypts and authenticates a `VIT1` AES-256-GCM envelope.
pub fn unseal_bytes(data_dir: &Path, envelope: &[u8]) -> Result<Vec<u8>, KeystoreError> {
    if !is_sealed_envelope(envelope) {
        return Err(KeystoreError::InvalidEnvelope);
    }
    let key = load_or_create_master_key(data_dir)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| KeystoreError::InvalidEnvelope)?;
    let nonce = Nonce::from_slice(&envelope[4..16]);
    cipher
        .decrypt(nonce, &envelope[16..])
        .map_err(|_| KeystoreError::AuthFailed)
}

/// Encrypts a UTF-8 secret string into `"enc:v1:<base64>"`. Empty strings remain empty.
pub fn seal_string(data_dir: &Path, plain: &str) -> Result<String, KeystoreError> {
    if plain.is_empty() {
        return Ok(String::new());
    }
    let env = seal_bytes(data_dir, plain.as_bytes())?;
    Ok(format!("{STRING_PREFIX}{}", B64_STD.encode(env)))
}

/// Decrypts an `"enc:v1:<base64>"` string. Returns `Err` if the string is tampered or unreadable.
pub fn unseal_string(data_dir: &Path, encoded: &str) -> Result<String, KeystoreError> {
    let b64 = encoded
        .strip_prefix(STRING_PREFIX)
        .ok_or(KeystoreError::InvalidEnvelope)?;
    let env = B64_STD.decode(b64)?;
    let pt = unseal_bytes(data_dir, &env)?;
    String::from_utf8(pt).map_err(|_| KeystoreError::InvalidUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "vitter_keystore_{name}_{}_{}",
            std::process::id(),
            rand::random::<u32>()
        ))
    }

    #[test]
    fn seal_unseal_roundtrip_and_tamper_rejection() {
        let dir = temp_dir("roundtrip");
        let secret = b"account-identity-private-key-material";
        let env = seal_bytes(&dir, secret).expect("seal");
        assert!(is_sealed_envelope(&env));
        assert_ne!(&env[16..], secret);

        let pt = unseal_bytes(&dir, &env).expect("unseal");
        assert_eq!(pt, secret);

        // Tampering any ciphertext byte must fail GCM authentication
        let mut tampered = env.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(matches!(
            unseal_bytes(&dir, &tampered),
            Err(KeystoreError::AuthFailed)
        ));

        // String sealing roundtrip
        let enc_s = seal_string(&dir, "deadbeef").expect("seal_string");
        assert!(enc_s.starts_with(STRING_PREFIX));
        assert!(!enc_s.contains("deadbeef"));
        assert_eq!(unseal_string(&dir, &enc_s).expect("unseal_string"), "deadbeef");

        // Unsealing with a different profile's master key must fail authentication
        let other_dir = temp_dir("other_profile");
        assert!(matches!(
            unseal_bytes(&other_dir, &env),
            Err(KeystoreError::AuthFailed)
        ));

        // Corrupted DPAPI / keyfile on disk (in a profile without an OS keyring entry) must return Err
        let corrupt_dir = temp_dir("corrupt_keyfile");
        std::fs::create_dir_all(&corrupt_dir).expect("mkdir corrupt_dir");
        std::fs::write(master_key_path(&corrupt_dir), b"corrupted-key-material")
            .expect("corrupt keyfile");
        assert!(unseal_bytes(&corrupt_dir, &env).is_err());

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other_dir);
        let _ = std::fs::remove_dir_all(&corrupt_dir);
    }
}
