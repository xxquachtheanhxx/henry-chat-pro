//! Lưu mật khẩu proxy được mã hóa theo tài khoản Windows (DPAPI) thay vì plaintext.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const VAULT_FILE: &str = "proxy_secrets.dat";
const VAULT_BACKUP: &str = "proxy_secrets.dat.bak";
static SECRETS_LOCK: Mutex<()> = Mutex::new(());

#[cfg(target_os = "windows")]
mod dpapi {
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut std::ffi::c_void,
            p_prompt_struct: *mut std::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut std::ffi::c_void,
            p_prompt_struct: *mut std::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const ENTROPY: &[u8] = b"HenryChatPro.ProxyVault.v1";

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = DataBlob {
            cb_data: u32::try_from(plain.len()).map_err(|_| "Dữ liệu quá lớn".to_string())?,
            pb_data: plain.as_ptr() as *mut u8,
        };
        let entropy = DataBlob {
            cb_data: ENTROPY.len() as u32,
            pb_data: ENTROPY.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &mut input,
                ptr::null(),
                &entropy,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("Không mã hóa được mật khẩu bằng Windows DPAPI".to_string());
        }
        let bytes = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(output.pb_data as *mut std::ffi::c_void);
        }
        Ok(bytes)
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = DataBlob {
            cb_data: u32::try_from(cipher.len()).map_err(|_| "Dữ liệu quá lớn".to_string())?,
            pb_data: cipher.as_ptr() as *mut u8,
        };
        let entropy = DataBlob {
            cb_data: ENTROPY.len() as u32,
            pb_data: ENTROPY.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &mut input,
                ptr::null_mut(),
                &entropy,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("Không giải mã được kho mật khẩu proxy (DPAPI)".to_string());
        }
        let bytes = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(output.pb_data as *mut std::ffi::c_void);
        }
        Ok(bytes)
    }
}

#[cfg(not(target_os = "windows"))]
mod dpapi {
    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.to_vec())
    }
    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        Ok(cipher.to_vec())
    }
}

fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = target.with_file_name(format!(
        "{}.{}.tmp",
        target.file_name().and_then(|n| n.to_str()).unwrap_or("vault"),
        std::process::id()
    ));
    {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
    }
    if let Err(err) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        return Err(err.to_string());
    }
    Ok(())
}

fn load_vault_unlocked(base: &Path) -> Result<HashMap<String, String>, String> {
    let primary = base.join(VAULT_FILE);
    let backup = base.join(VAULT_BACKUP);

    let read_map = |path: &Path| -> Result<Option<HashMap<String, String>>, String> {
        if !path.is_file() {
            return Ok(None);
        }
        let cipher = fs::read(path).map_err(|e| e.to_string())?;
        if cipher.is_empty() {
            return Ok(Some(HashMap::new()));
        }
        let plain = dpapi::unprotect(&cipher)?;
        let map: HashMap<String, String> =
            serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
        Ok(Some(map))
    };

    match read_map(&primary) {
        Ok(Some(map)) => Ok(map),
        Ok(None) => match read_map(&backup) {
            Ok(Some(map)) => Ok(map),
            Ok(None) => Ok(HashMap::new()),
            Err(err) => Err(err),
        },
        Err(err) => match read_map(&backup) {
            Ok(Some(map)) => Ok(map),
            _ => Err(err),
        },
    }
}

fn save_vault_unlocked(base: &Path, map: &HashMap<String, String>) -> Result<(), String> {
    fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let primary = base.join(VAULT_FILE);
    let backup = base.join(VAULT_BACKUP);

    if primary.is_file() {
        if let Ok(existing) = fs::read(&primary) {
            if !existing.is_empty() {
                let _ = atomic_write_bytes(&backup, &existing);
            }
        }
    }

    let plain = serde_json::to_vec(map).map_err(|e| e.to_string())?;
    let cipher = dpapi::protect(&plain)?;
    atomic_write_bytes(&primary, &cipher)
}

pub fn set_password_in_dir(base: &Path, profile_id: &str, password: &str) -> Result<(), String> {
    if profile_id.trim().is_empty() {
        return Err("Mã tài khoản không hợp lệ".to_string());
    }
    let _guard = SECRETS_LOCK
        .lock()
        .map_err(|_| "Không khóa được kho mật khẩu proxy".to_string())?;
    let mut map = load_vault_unlocked(base)?;
    if password.is_empty() {
        map.remove(profile_id);
    } else {
        map.insert(profile_id.to_string(), password.to_string());
    }
    save_vault_unlocked(base, &map)
}

pub fn get_password_from_dir(base: &Path, profile_id: &str) -> Result<Option<String>, String> {
    let _guard = SECRETS_LOCK
        .lock()
        .map_err(|_| "Không khóa được kho mật khẩu proxy".to_string())?;
    let map = load_vault_unlocked(base)?;
    Ok(map.get(profile_id).cloned())
}

pub fn app_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("hcp-sec-{tag}-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn roundtrip_and_delete_secret_in_dpapi_vault() {
        let dir = temp_dir("dpapi");
        set_password_in_dir(&dir, "acc_1", "s3cr3t!Pass").unwrap();
        let raw_on_disk = fs::read(dir.join(VAULT_FILE)).unwrap();
        #[cfg(target_os = "windows")]
        assert!(!String::from_utf8_lossy(&raw_on_disk).contains("s3cr3t!Pass"));

        assert_eq!(
            get_password_from_dir(&dir, "acc_1").unwrap().as_deref(),
            Some("s3cr3t!Pass")
        );
        set_password_in_dir(&dir, "acc_1", "").unwrap();
        assert_eq!(get_password_from_dir(&dir, "acc_1").unwrap(), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
