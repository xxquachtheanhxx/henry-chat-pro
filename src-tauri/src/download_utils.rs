use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches(['.', ' '])
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    for prefix in ["COM", "LPT"] {
        if let Some(suffix) = stem.strip_prefix(prefix) {
            let mut chars = suffix.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                if (ch.is_ascii_digit() && ch != '0') || matches!(ch, '¹' | '²' | '³') {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn sanitize_path_component(input: &str, fallback: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    let mut limited: String = trimmed
        .chars()
        .take(80)
        .collect::<String>()
        .trim_end_matches(['.', ' '])
        .to_string();
    if limited.is_empty() {
        limited = fallback.to_string();
    }
    if is_windows_reserved_name(&limited) {
        format!("_{limited}")
    } else {
        limited
    }
}

pub(crate) fn sanitize_download_name(path_or_name: &str) -> String {
    let name = Path::new(path_or_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path_or_name);
    sanitize_path_component(name, "download.bin")
}

/// Tên thư mục profile vừa dễ đọc vừa không trùng khi hai tài khoản cùng tên.
/// `profile_id` luôn được giữ ở cuối để không bị cắt mất khi tên hiển thị quá dài.
pub(crate) fn profile_dir_component(profile_name: &str, profile_id: &str) -> String {
    let id = sanitize_path_component(profile_id, "profile");
    let name = sanitize_path_component(profile_name, "profile");
    if name.eq_ignore_ascii_case(&id) {
        return id;
    }

    let suffix = format!(" ({id})");
    let budget = 80usize.saturating_sub(suffix.chars().count());
    let trimmed_name = name
        .chars()
        .take(budget)
        .collect::<String>()
        .trim_end_matches(['.', ' '])
        .to_string();
    if trimmed_name.is_empty() {
        id
    } else {
        format!("{trimmed_name}{suffix}")
    }
}

pub(crate) fn reserve_download_path(
    reserved_downloads: &Mutex<HashSet<PathBuf>>,
    dir: &Path,
    file_name: &str,
) -> Result<PathBuf, String> {
    let clean_name = sanitize_download_name(file_name);
    let candidate_path = Path::new(&clean_name);
    let stem = candidate_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download")
        .to_string();
    let ext = candidate_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();

    let mut reserved = reserved_downloads.lock().map_err(|e| e.to_string())?;
    for i in 0..1000 {
        let candidate = if i == 0 {
            dir.join(&clean_name)
        } else {
            dir.join(format!("{stem} ({i}){ext}"))
        };
        let key = reservation_key(&candidate);
        if !candidate.exists() && !reserved.contains(&key) {
            reserved.insert(key);
            return Ok(candidate);
        }
    }
    Err("Không tìm được tên file trống để lưu".to_string())
}

fn reservation_key(path: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    }
    #[cfg(not(target_os = "windows"))]
    {
        path.to_path_buf()
    }
}

pub(crate) fn release_download_reservation(
    reserved_downloads: &Mutex<HashSet<PathBuf>>,
    path: &Path,
) {
    if let Ok(mut reserved) = reserved_downloads.lock() {
        reserved.remove(&reservation_key(path));
    }
}

pub(crate) fn create_download_dirs(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn download_names_are_sanitized_for_windows() {
        assert_eq!(sanitize_download_name("report.pdf"), "report.pdf");
        assert_eq!(sanitize_download_name("bad:name?.txt"), "bad_name_.txt");
        assert_eq!(sanitize_download_name("CON"), "_CON");
        assert_eq!(sanitize_download_name("NUL.txt"), "_NUL.txt");
        assert_eq!(sanitize_download_name("COM1.pdf"), "_COM1.pdf");
        assert_eq!(sanitize_download_name("..."), "download.bin");
    }

    #[test]
    fn profile_dir_keeps_id_suffix_for_long_names() {
        let long = "zalo ".repeat(40);
        let dir = profile_dir_component(&long, "acc_1x2y3");
        assert!(dir.ends_with("(acc_1x2y3)"));
        assert!(dir.chars().count() <= 80);
        assert_eq!(profile_dir_component("acc_1x2y3", "acc_1x2y3"), "acc_1x2y3");
        assert_eq!(profile_dir_component("Zalo Công Việc", "zalo_cong_viec"), "Zalo Công Việc (zalo_cong_viec)");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn download_name_uses_only_file_name_from_suggested_path() {
        assert_eq!(
            sanitize_download_name("C:\\Users\\Henry\\Downloads\\..\\evil?.zip"),
            "evil_.zip"
        );
    }

    #[test]
    fn reserved_downloads_prevent_duplicate_targets() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("hcp-download-test-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let reserved = Mutex::new(HashSet::new());

        let first = reserve_download_path(&reserved, &dir, "report.pdf").unwrap();
        let second = reserve_download_path(&reserved, &dir, "report.pdf").unwrap();
        assert_eq!(first.file_name().unwrap(), "report.pdf");
        assert_eq!(second.file_name().unwrap(), "report (1).pdf");

        fs::write(&first, b"done").unwrap();
        release_download_reservation(&reserved, &first);
        let third = reserve_download_path(&reserved, &dir, "report.pdf").unwrap();
        assert_eq!(third.file_name().unwrap(), "report (2).pdf");

        let _ = fs::remove_dir_all(&dir);
    }
}
