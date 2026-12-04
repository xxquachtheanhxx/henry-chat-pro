use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const PRIMARY_FILE: &str = "workspace_snapshot.json";
const BACKUP_FILE: &str = "workspace_snapshot.json.bak";
const CORRUPT_FILE: &str = "workspace_snapshot.json.corrupt";

static SNAPSHOT_IO_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    Missing,
    Ok,
    RecoveredBak,
    Corrupt,
}

#[derive(Debug, Clone, Serialize)]
pub struct SnapshotLoadResult {
    pub status: SnapshotStatus,
    pub payload: Option<String>,
    pub error: Option<String>,
}

fn is_valid_snapshot_json(raw: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    val.is_object()
}

fn atomic_write_file(target: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_name = format!(
        "{}.{}.tmp",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("snapshot"),
        std::process::id()
    );
    let tmp = target.with_file_name(tmp_name);
    {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        file.write_all(contents.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
    }
    if let Err(err) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        return Err(err.to_string());
    }
    Ok(())
}

pub fn save_snapshot_to_dir(base: &Path, payload: &str) -> Result<(), String> {
    if !is_valid_snapshot_json(payload) {
        return Err("Dữ liệu snapshot không phải JSON hợp lệ".to_string());
    }
    let _guard = SNAPSHOT_IO_LOCK
        .lock()
        .map_err(|_| "Không khóa được luồng ghi snapshot".to_string())?;
    fs::create_dir_all(base).map_err(|e| e.to_string())?;

    let primary = base.join(PRIMARY_FILE);
    let backup = base.join(BACKUP_FILE);

    if primary.is_file() {
        if let Ok(existing) = fs::read_to_string(&primary) {
            if is_valid_snapshot_json(&existing) {
                let _ = atomic_write_file(&backup, &existing);
            } else {
                let _ = atomic_write_file(&base.join(CORRUPT_FILE), &existing);
            }
        }
    }

    atomic_write_file(&primary, payload)
}

pub fn load_snapshot_from_dir(base: &Path) -> Result<SnapshotLoadResult, String> {
    let _guard = SNAPSHOT_IO_LOCK
        .lock()
        .map_err(|_| "Không khóa được luồng đọc snapshot".to_string())?;
    let primary = base.join(PRIMARY_FILE);
    let backup = base.join(BACKUP_FILE);

    let read_valid = |path: &Path| -> Result<Option<String>, String> {
        if !path.is_file() {
            return Ok(None);
        }
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        if is_valid_snapshot_json(&raw) {
            Ok(Some(raw))
        } else {
            Err("Tệp sao lưu bị hỏng định dạng JSON".to_string())
        }
    };

    let primary_err = match read_valid(&primary) {
        Ok(Some(raw)) => {
            return Ok(SnapshotLoadResult {
                status: SnapshotStatus::Ok,
                payload: Some(raw),
                error: None,
            });
        }
        Ok(None) => None,
        Err(err) => Some(err),
    };

    match read_valid(&backup) {
        Ok(Some(raw)) => {
            // Preserve corrupt primary before restoring backup
            if primary.is_file() {
                if let Ok(bad) = fs::read_to_string(&primary) {
                    let _ = atomic_write_file(&base.join(CORRUPT_FILE), &bad);
                }
            }
            let _ = atomic_write_file(&primary, &raw);
            Ok(SnapshotLoadResult {
                status: SnapshotStatus::RecoveredBak,
                payload: Some(raw),
                error: primary_err,
            })
        }
        Ok(None) => {
            if let Some(err) = primary_err {
                Ok(SnapshotLoadResult {
                    status: SnapshotStatus::Corrupt,
                    payload: None,
                    error: Some(err),
                })
            } else {
                Ok(SnapshotLoadResult {
                    status: SnapshotStatus::Missing,
                    payload: None,
                    error: None,
                })
            }
        }
        Err(bak_err) => Ok(SnapshotLoadResult {
            status: SnapshotStatus::Corrupt,
            payload: None,
            error: Some(primary_err.unwrap_or(bak_err)),
        }),
    }
}

pub fn app_data_dir_or_err(app: &tauri::AppHandle) -> Result<PathBuf, String> {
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
        let dir = std::env::temp_dir().join(format!("hcp-snap-{tag}-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_snapshot_reports_missing() {
        let dir = temp_dir("missing");
        let res = load_snapshot_from_dir(&dir).unwrap();
        assert_eq!(res.status, SnapshotStatus::Missing);
        assert!(res.payload.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_rejects_invalid_json_and_rotates_backup() {
        let dir = temp_dir("rotate");
        assert!(save_snapshot_to_dir(&dir, "{not json").is_err());

        save_snapshot_to_dir(&dir, r#"{"accounts":[{"id":"a1"}]}"#).unwrap();
        save_snapshot_to_dir(&dir, r#"{"accounts":[{"id":"a2"}]}"#).unwrap();

        let res = load_snapshot_from_dir(&dir).unwrap();
        assert_eq!(res.status, SnapshotStatus::Ok);
        assert!(res.payload.unwrap().contains("a2"));
        assert!(fs::read_to_string(dir.join(BACKUP_FILE)).unwrap().contains("a1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_primary_recovers_from_backup() {
        let dir = temp_dir("recover");
        save_snapshot_to_dir(&dir, r#"{"accounts":[{"id":"good"}]}"#).unwrap();
        save_snapshot_to_dir(&dir, r#"{"accounts":[{"id":"newer"}]}"#).unwrap();

        fs::write(dir.join(PRIMARY_FILE), "{corrupt").unwrap();
        let res = load_snapshot_from_dir(&dir).unwrap();
        assert_eq!(res.status, SnapshotStatus::RecoveredBak);
        assert!(res.payload.unwrap().contains("good"));
        assert!(dir.join(CORRUPT_FILE).is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn both_corrupt_reports_corrupt_without_losing_error() {
        let dir = temp_dir("both-corrupt");
        fs::write(dir.join(PRIMARY_FILE), "bad1").unwrap();
        fs::write(dir.join(BACKUP_FILE), "bad2").unwrap();
        let res = load_snapshot_from_dir(&dir).unwrap();
        assert_eq!(res.status, SnapshotStatus::Corrupt);
        assert!(res.payload.is_none());
        assert!(res.error.is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
