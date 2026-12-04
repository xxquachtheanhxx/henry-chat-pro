//! Henry Chat Pro — Backend workspace đa tài khoản web.
//!
//! Phạm vi duy nhất của lớp Rust:
//! 1. Mỗi tài khoản (profile) chạy trong một WebView2 riêng với thư mục dữ liệu riêng
//!    -> giữ phiên đăng nhập độc lập cho từng tài khoản của cùng một website.
//! 2. Nhúng các cửa sổ đó khít vào phần bên phải cửa sổ chính (Win32 SetWindowPos).
//! 3. Tiêm script giám sát tin nhắn (chỉ đọc DOM, không lưu nội dung tin nhắn).
//!
//! Toàn bộ phần kho dữ liệu Zalo (quét LevelDB, backup, Google Drive, bơm lịch sử vào web chat)
//! đã được loại bỏ: đó là hướng đi không khả thi và không còn thuộc phạm vi sản phẩm.

mod bridge;
mod download_utils;
mod net;
mod popup;
mod portable;
mod scripts;
mod secrets;
mod snapshot;
mod update;
mod win32;

use download_utils::{
    create_download_dirs, profile_dir_component, release_download_reservation, reserve_download_path,
    sanitize_download_name, sanitize_path_component,
};
use win32::{
    repaint_webview, set_webview_power, win32_allow_drag_drop_messages, win32_attach_as_child,
    win32_hide_hwnd, win32_show_hwnd,
};

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Size, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
// Chỉ dùng cho nhánh dự phòng ngoài Windows (sản phẩm chính chạy Win32).
#[cfg(not(target_os = "windows"))]
use tauri::{PhysicalPosition, PhysicalSize, Position};

const DEFAULT_SIDEBAR_LOGICAL_WIDTH: f64 = 310.0;

/// Sự kiện tin nhắn do script giám sát trong WebView của từng tài khoản gửi về.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileAlertEvent {
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub unread_count: u32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
}

/// Cấu hình web riêng của từng profile (hiện có proxy; vân tay sẽ thêm ở P2).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrivacyConfig {
    #[serde(default)]
    pub block_read_receipts: bool,
    #[serde(default)]
    pub block_typing: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileWebConfig {
    #[serde(default)]
    pub proxy: net::ProxyConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
}

pub struct WorkspaceState {
    pub app_handle: Mutex<Option<AppHandle>>,
    pub active_chat_label: Mutex<Option<String>>,
    pub modal_overlay_open: Mutex<bool>,
    pub allow_exit: Mutex<bool>,
    pub window_op_lock: Mutex<()>,
    pub created_hwnds: Mutex<HashMap<String, isize>>,
    pub sidebar_logical_width: Mutex<f64>,
    /// Phần chiều ngang chừa ở bên phải khung chat (khi rail/khung tài khoản nằm bên phải).
    pub right_inset_logical: Mutex<f64>,
    pub last_bounds: Mutex<Option<(String, i32, i32, u32, u32)>>,
    pub profile_notify_enabled: Mutex<HashMap<String, bool>>,
    /// label cửa sổ chat -> thời điểm dùng gần nhất (epoch ms)
    pub last_used: Mutex<HashMap<String, u64>>,
    /// Số WebView được giữ chạy đồng thời (0 = không giới hạn)
    pub max_live_webviews: Mutex<usize>,
    pub minimize_to_tray: Mutex<bool>,
    pub tray_profiles: Mutex<Vec<(String, String, String)>>, // (id, name, platform_name)
    pub privacy_mode: Mutex<(bool, bool)>, // (block_read_receipts, block_typing)
    /// Cho mọi tài khoản bị ẩn "ngủ" (TrySuspend). Tắt thì chỉ tài khoản tắt thông báo mới ngủ.
    pub sleep_hidden_profiles: Mutex<bool>,
    /// label cửa sổ chat -> profile_id
    pub label_profile: Mutex<HashMap<String, String>>,
    /// label cửa sổ chat -> nonce bí mật cho title IPC
    pub ipc_nonces: Mutex<HashMap<String, String>>,
    /// Đường dẫn file tải đang được WebView2 giữ chỗ để không ghi đè nhau.
    pub reserved_downloads: Mutex<HashSet<PathBuf>>,
}

impl WorkspaceState {
    pub fn new() -> Self {
        Self {
            app_handle: Mutex::new(None),
            active_chat_label: Mutex::new(None),
            modal_overlay_open: Mutex::new(false),
            allow_exit: Mutex::new(false),
            window_op_lock: Mutex::new(()),
            created_hwnds: Mutex::new(HashMap::new()),
            sidebar_logical_width: Mutex::new(DEFAULT_SIDEBAR_LOGICAL_WIDTH),
            right_inset_logical: Mutex::new(0.0),
            last_bounds: Mutex::new(None),
            profile_notify_enabled: Mutex::new(HashMap::new()),
            last_used: Mutex::new(HashMap::new()),
            max_live_webviews: Mutex::new(3),
            minimize_to_tray: Mutex::new(true),
            tray_profiles: Mutex::new(Vec::new()),
            privacy_mode: Mutex::new((false, false)),
            sleep_hidden_profiles: Mutex::new(false),
            label_profile: Mutex::new(HashMap::new()),
            ipc_nonces: Mutex::new(HashMap::new()),
            reserved_downloads: Mutex::new(HashSet::new()),
        }
    }

    pub fn is_profile_notify_enabled(&self, profile_id: &str) -> bool {
        self.profile_notify_enabled
            .lock()
            .ok()
            .and_then(|m| m.get(profile_id).copied())
            .unwrap_or(true)
    }

    /// Tài khoản bị ẩn có được "ngủ" không: luôn ngủ nếu tắt thông báo, còn lại theo cài đặt.
    pub fn should_sleep_hidden(&self, label: &str) -> bool {
        if self.sleep_hidden_profiles.lock().map(|g| *g).unwrap_or(false) {
            return true;
        }
        self.label_profile
            .lock()
            .ok()
            .and_then(|m| m.get(label).cloned())
            .map(|profile_id| !self.is_profile_notify_enabled(&profile_id))
            .unwrap_or(false)
    }

    pub fn emit_profile_event(&self, event: ProfileAlertEvent) {
        if event.profile_id.is_empty() || !matches!(event.kind.as_str(), "message" | "unread" | "switch_profile") {
            return;
        }
        if let Some(app) = self.app_handle.lock().ok().and_then(|g| g.clone()) {
            let _ = app.emit_to("main", "bch-profile-event", &event);
        }
    }

    /// Kênh IPC qua `document.title`: trang web từ xa không cần quyền Tauri, không bị CSP chặn.
    /// Xác thực bằng nonce sinh riêng cho từng WebView để script trang không giả mạo được.
    pub fn handle_webview_title_ipc(
        &self,
        title: &str,
        label: &str,
        platform: &str,
        profile_id: &str,
    ) {
        let expected_nonce = self
            .ipc_nonces
            .lock()
            .ok()
            .and_then(|m| m.get(label).cloned());
        let Some(expected_nonce) = expected_nonce else {
            return;
        };

        if let Some(rest) = title.strip_prefix("__BCH_EVENT__:") {
            let Some((nonce, after_nonce)) = rest.split_once(':') else {
                return;
            };
            if nonce != expected_nonce {
                return;
            }
            if let Some((_seq, json_str)) = after_nonce.split_once(':') {
                if let Ok(mut event) = serde_json::from_str::<ProfileAlertEvent>(json_str) {
                    event.platform = platform.to_string();
                    event.profile_id = profile_id.to_string();
                    if matches!(event.kind.as_str(), "message" | "unread") {
                        self.emit_profile_event(event);
                    }
                }
            }
        } else if let Some(rest) = title.strip_prefix("__BCH_SWITCH_PROFILE__:") {
            let Some((nonce, pid)) = rest.split_once(':') else {
                return;
            };
            if nonce != expected_nonce {
                return;
            }
            let pid = pid.trim().to_string();
            if !pid.is_empty() {
                self.emit_profile_event(ProfileAlertEvent {
                    profile_id: pid,
                    platform: String::new(),
                    kind: "switch_profile".to_string(),
                    unread_count: 0,
                    title: String::new(),
                    body: String::new(),
                });
            }
        }
    }
}

fn require_main_window(window: &tauri::WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("Cửa sổ không có quyền thực hiện thao tác này".to_string())
    }
}

fn generate_ipc_nonce() -> String {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(
                h_algorithm: *mut std::ffi::c_void,
                pb_buffer: *mut u8,
                cb_buffer: u32,
                dw_flags: u32,
            ) -> i32;
        }
        let mut buf = [0u8; 16];
        let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), 16, 2) };
        if status == 0 {
            return buf.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u64(current_epoch_ms());
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u32(std::process::id());
    format!("{:016x}{:016x}", h1.finish(), h2.finish())
}

fn is_trusted_media_origin(url: &tauri::Url, expected_host: Option<&str>) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    let matches_domain = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    if matches_domain("zalo.me")
        || matches_domain("messenger.com")
        || matches_domain("facebook.com")
        || matches_domain("telegram.org")
        || matches_domain("whatsapp.com")
    {
        return true;
    }
    if let Some(expected) = expected_host {
        let expected = expected.to_ascii_lowercase();
        if host == expected || host.ends_with(&format!(".{expected}")) {
            return true;
        }
    }
    false
}

/// Telegram Web K giữ cache ảnh cũ trong EBWebView -> xóa 1 lần cho mỗi profile để media hiển thị lại.
fn repair_telegram_profile_media_cache(profile_dir: &Path) {
    let marker = profile_dir.join(".bch_telegram_media_fix_v4");
    if marker.exists() {
        return;
    }
    let default_dir = profile_dir.join("EBWebView").join("Default");
    if default_dir.exists() {
        for folder in ["Cache", "Code Cache"] {
            let target = default_dir.join(folder);
            if target.exists() {
                let _ = fs::remove_dir_all(&target);
            }
        }
    }
    let _ = fs::write(marker, "healed_v4");
}

pub(crate) fn current_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Đóng bớt WebView của các tài khoản ít dùng gần đây để giới hạn RAM.
/// Phiên đăng nhập vẫn nằm trên ổ đĩa (`chat_profiles/...`) nên mở lại vẫn còn đăng nhập.
fn evict_idle_webviews(app: &AppHandle, state: &Arc<WorkspaceState>) {
    let limit = state.max_live_webviews.lock().map(|g| *g).unwrap_or(3);
    if limit == 0 {
        return;
    }

    let active = state.active_chat_label.lock().ok().and_then(|g| g.clone());
    let labels: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|l| l.starts_with("chat_"))
        .cloned()
        .collect();
    if labels.len() <= limit {
        return;
    }

    let last_used = state.last_used.lock().map(|m| m.clone()).unwrap_or_default();
    let mut candidates: Vec<(u64, String)> = labels
        .iter()
        .filter(|l| Some((*l).clone()) != active)
        .map(|l| (last_used.get(l).copied().unwrap_or(0), l.clone()))
        .collect();
    candidates.sort_by_key(|(ts, _)| *ts);

    let to_close = labels.len().saturating_sub(limit);
    for (_, label) in candidates.into_iter().take(to_close) {
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.close();
        }
        if let Ok(mut map) = state.created_hwnds.lock() {
            map.remove(&label);
        }
        if let Ok(mut m) = state.last_used.lock() {
            m.remove(&label);
        }
        if let Ok(mut m) = state.label_profile.lock() {
            m.remove(&label);
        }
        net::release_relay(&label);
    }
}

/// `platform` và `profile_id` được ghép thẳng vào đường dẫn `chat_profiles/<platform>/<profile_id>`:
/// chỉ nhận chữ, số, `_`, `-` để không thể trỏ ra ngoài thư mục dữ liệu (`..`, `\`, `/`, `C:`).
fn validate_profile_ref(platform: &str, profile_id: &str) -> Result<(), String> {
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 80
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    if ok(platform) && ok(profile_id) {
        Ok(())
    } else {
        Err("Mã nền tảng hoặc mã tài khoản không hợp lệ".to_string())
    }
}

fn make_window_label(platform: &str, profile_id: &str) -> String {
    let clean_plat: String = platform
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let clean_id: String = profile_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("chat_{}_{}", clean_plat, clean_id)
}

const APP_DOWNLOAD_FOLDER: &str = "Henry Chat Pro";
static CUSTOM_DOWNLOAD_DIR: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

#[derive(Debug, Serialize, Deserialize)]
struct DownloadSettingsFile {
    #[serde(default)]
    custom_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct DownloadDirInfo {
    /// Thư mục gốc do người dùng chọn; bằng Downloads khi đang dùng mặc định.
    base: String,
    /// Thư mục thật sự nhận file (`<base>/Henry Chat Pro`).
    effective: String,
}

fn custom_download_dir() -> &'static Mutex<Option<PathBuf>> {
    CUSTOM_DOWNLOAD_DIR.get_or_init(|| Mutex::new(None))
}

fn download_settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("download_settings.json"))
}

fn load_download_dir_setting(app: &AppHandle) {
    let Ok(path) = download_settings_path(app) else { return };
    let Ok(raw) = fs::read_to_string(path) else { return };
    let Ok(parsed) = serde_json::from_str::<DownloadSettingsFile>(&raw) else {
        return;
    };
    if let Ok(mut guard) = custom_download_dir().lock() {
        *guard = parsed
            .custom_dir
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
    }
}

fn save_download_dir_setting(app: &AppHandle) -> Result<(), String> {
    let path = download_settings_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let custom_dir = custom_download_dir()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|p| p.to_string_lossy().to_string()));
    let payload = DownloadSettingsFile { custom_dir };
    fs::write(
        &path,
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn default_download_base(app: &AppHandle) -> PathBuf {
    if let Some(dir) = portable::data_dir() {
        return dir.join("Downloads");
    }
    if let Ok(dir) = app.path().download_dir() {
        return dir;
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Downloads");
    }
    app.path()
        .app_local_data_dir()
        .map(|p| p.join("Downloads"))
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn download_base_dir(app: &AppHandle) -> PathBuf {
    custom_download_dir()
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| default_download_base(app))
}

fn app_download_dir_path(app: &AppHandle) -> PathBuf {
    let base = download_base_dir(app);
    let already_app_dir = base
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case(APP_DOWNLOAD_FOLDER))
        .unwrap_or(false);
    if already_app_dir {
        base
    } else {
        base.join(APP_DOWNLOAD_FOLDER)
    }
}

/// Gốc chứa mọi file tải của app. Nếu người dùng đã chọn đúng thư mục
/// `Henry Chat Pro` thì dùng trực tiếp, còn lại tự thêm thư mục con này.
pub(crate) fn app_download_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app_download_dir_path(app);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn resolve_profile_download_path(
    app: &AppHandle,
    state: &WorkspaceState,
    platform: &str,
    profile_dir_name: &str,
    suggested_name: &str,
) -> Result<PathBuf, String> {
    let dir = app_download_dir(app)?
        .join(sanitize_path_component(platform, "platform"))
        .join(sanitize_path_component(profile_dir_name, "profile"));
    create_download_dirs(&dir)?;
    reserve_download_path(&state.reserved_downloads, &dir, suggested_name)
}

/// Gắn `DownloadStarting` cho WebView2 của từng profile để tải thẳng về
/// `Downloads/Henry Chat Pro` hoặc `<thư mục đã chọn>/Henry Chat Pro`.
#[cfg(target_os = "windows")]
fn attach_download_handler(
    win: &tauri::WebviewWindow,
    app: AppHandle,
    state: Arc<WorkspaceState>,
    platform: String,
    profile_name: String,
    profile_id: String,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_4, COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
    };
    use webview2_com::{take_pwstr, DownloadStartingEventHandler, StateChangedEventHandler};
    use windows::core::{HSTRING, Interface, PWSTR};

    let _ = win.with_webview(move |pw| unsafe {
        let controller = pw.controller();
        let Ok(core) = controller.CoreWebView2() else {
            eprintln!("[downloads] CoreWebView2 chưa sẵn sàng");
            return;
        };
        let Ok(webview4) = core.cast::<ICoreWebView2_4>() else {
            eprintln!("[downloads] runtime WebView2 chưa hỗ trợ ICoreWebView2_4");
            return;
        };

        let app_c = app.clone();
        let state_c = Arc::clone(&state);
        let platform_c = platform.clone();
        let profile_c = profile_dir_component(&profile_name, &profile_id);
        let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };

            let suggested = {
                let mut raw = PWSTR::null();
                if args.ResultFilePath(&mut raw).is_ok() && !raw.is_null() {
                    take_pwstr(raw)
                } else {
                    String::new()
                }
            };
            let file_name = if suggested.trim().is_empty() {
                "download.bin".to_string()
            } else {
                sanitize_download_name(&suggested)
            };

            let target = match resolve_profile_download_path(
                &app_c,
                &state_c,
                &platform_c,
                &profile_c,
                &file_name,
            ) {
                Ok(path) => path,
                Err(err) => {
                    eprintln!("[downloads] không chọn được đích lưu: {err}");
                    let _ = app_c.emit_to(
                        "main",
                        "bch-download-event",
                        serde_json::json!({
                            "status": "error",
                            "fileName": file_name,
                            "error": err,
                        }),
                    );
                    let _ = args.SetCancel(true);
                    return Ok(());
                }
            };

            // Nhả đường dẫn khỏi danh sách giữ chỗ khi download kết thúc
            // để lần sau có thể tái sử dụng tên nếu file đã bị xoá.
            let mut release_on_done = false;
            if let Ok(download) = args.DownloadOperation() {
                let state_for_done = Arc::clone(&state_c);
                let target_for_done = target.clone();
                let app_for_done = app_c.clone();
                let file_for_done = file_name.clone();
                let done_handler = StateChangedEventHandler::create(Box::new(
                    move |download_op, _| {
                        let Some(download_op) = download_op else { return Ok(()) };
                        let mut status = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                        download_op.State(&mut status)?;
                        if status != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                            release_download_reservation(
                                &state_for_done.reserved_downloads,
                                &target_for_done,
                            );
                            if status == webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                                let _ = app_for_done.emit_to(
                                    "main",
                                    "bch-download-event",
                                    serde_json::json!({
                                        "status": "interrupted",
                                        "fileName": file_for_done,
                                        "path": target_for_done.to_string_lossy(),
                                    }),
                                );
                            }
                        }
                        Ok(())
                    },
                ));
                let mut state_token = 0i64;
                release_on_done = download
                    .add_StateChanged(&done_handler, &mut state_token)
                    .is_ok();
            }

            let path = HSTRING::from(target.as_path());
            if let Err(err) = args.SetResultFilePath(&path) {
                release_download_reservation(&state_c.reserved_downloads, &target);
                return Err(err);
            }
            if let Err(err) = args.SetHandled(true) {
                if args.SetCancel(true).is_ok() {
                    release_download_reservation(&state_c.reserved_downloads, &target);
                }
                return Err(err);
            }
            if !release_on_done {
                eprintln!("[downloads] không theo dõi được trạng thái; giữ reservation tới khi app thoát");
            }
            Ok(())
        }));

        let mut token = 0i64;
        if let Err(err) = webview4.add_DownloadStarting(&handler, &mut token) {
            eprintln!("[downloads] không gắn được DownloadStarting: {err}");
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn attach_download_handler(
    _win: &tauri::WebviewWindow,
    _app: AppHandle,
    _state: Arc<WorkspaceState>,
    _platform: String,
    _profile_name: String,
    _profile_id: String,
) {
}

fn hide_chat_window_completely(win: &tauri::WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        // Cửa sổ con: chỉ cần SW_HIDE ở cấp HWND, không di chuyển để tránh lệch toạ độ client.
        if let Ok(hwnd) = win.hwnd() {
            win32_hide_hwnd(hwnd.0 as isize);
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = win.hide();
        let _ = win.set_position(Position::Physical(PhysicalPosition {
            x: -32000,
            y: -32000,
        }));
    }
}

/// Ẩn toàn bộ cửa sổ chat (cả trên luồng hiện tại lẫn đồng bộ trên Main UI Thread)
fn hide_all_chat_windows_everywhere(app: &AppHandle, state: &Arc<WorkspaceState>) {
    if let Ok(mut lb) = state.last_bounds.lock() {
        *lb = None;
    }
    let mut hwnds_to_hide: Vec<isize> = Vec::new();

    if let Ok(map) = state.created_hwnds.lock() {
        for &h in map.values() {
            if h != 0 {
                hwnds_to_hide.push(h);
            }
        }
    }

    for (label, win) in app.webview_windows() {
        if label.starts_with("chat_") {
            #[cfg(target_os = "windows")]
            if let Ok(hwnd) = win.hwnd() {
                let raw = hwnd.0 as isize;
                if raw != 0 && !hwnds_to_hide.contains(&raw) {
                    hwnds_to_hide.push(raw);
                }
            }
            hide_chat_window_completely(&win);
        }
    }

    for &raw_hwnd in &hwnds_to_hide {
        win32_hide_hwnd(raw_hwnd);
    }

    let app_clone = app.clone();
    let state_clone = Arc::clone(state);
    let _ = app.run_on_main_thread(move || {
        let modal_still_open = state_clone
            .modal_overlay_open
            .lock()
            .map(|g| *g)
            .unwrap_or(false);
        let main_minimized = app_clone
            .get_webview_window("main")
            .and_then(|w| w.is_minimized().ok())
            .unwrap_or(false);
        let no_active = state_clone
            .active_chat_label
            .lock()
            .map(|g| g.is_none())
            .unwrap_or(true);

        if modal_still_open || main_minimized || no_active {
            for (label, win) in app_clone.webview_windows() {
                if label.starts_with("chat_") {
                    hide_chat_window_completely(&win);
                }
            }
            for &raw_hwnd in &hwnds_to_hide {
                win32_hide_hwnd(raw_hwnd);
            }
        }
    });
}

/// Hiển thị lại cửa sổ chat đúng khung bên phải cửa sổ chính (chống gọi thừa & nháy khung hình)
fn show_chat_window_at_bounds(
    app: &AppHandle,
    state: &Arc<WorkspaceState>,
    active_label: &str,
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
) {
    if state
        .modal_overlay_open
        .lock()
        .map(|g| *g)
        .unwrap_or(false)
    {
        if let Ok(mut lb) = state.last_bounds.lock() {
            *lb = None;
        }
        hide_chat_window_completely(win);
        return;
    }

    let next_bounds = (active_label.to_string(), x, y, w, h);
    let win_visible = win.is_visible().unwrap_or(false);
    if let Ok(mut lb) = state.last_bounds.lock() {
        if win_visible && lb.as_ref() == Some(&next_bounds) {
            return;
        }
        *lb = Some(next_bounds.clone());
    }

    #[cfg(target_os = "windows")]
    let raw_hwnd = win.hwnd().map(|hwnd| hwnd.0 as isize).unwrap_or(0);
    #[cfg(not(target_os = "windows"))]
    let raw_hwnd: isize = 0;

    let win_clone = win.clone();
    let state_clone = Arc::clone(state);
    let _ = app.run_on_main_thread(move || {
        if state_clone
            .modal_overlay_open
            .lock()
            .map(|g| *g)
            .unwrap_or(false)
        {
            hide_chat_window_completely(&win_clone);
            return;
        }
        // Bỏ qua các frame kéo/thay đổi kích thước cũ đã lỗi thời trong hàng đợi
        if let Ok(lb) = state_clone.last_bounds.lock() {
            if lb.as_ref() != Some(&next_bounds) {
                return;
            }
        }
        // Windows: x,y là toạ độ CLIENT của cửa sổ chính (cửa sổ con tự di chuyển theo cha).
        // Không dùng API Tauri (set_size/set_position/show) vì chúng xử lý như cửa sổ top-level.
        #[cfg(target_os = "windows")]
        if raw_hwnd != 0 {
            win32_show_hwnd(raw_hwnd, x, y, w, h);
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = win_clone.set_size(Size::Physical(PhysicalSize {
                width: w,
                height: h,
            }));
            let _ = win_clone.set_position(Position::Physical(PhysicalPosition { x, y }));
            let _ = win_clone.show();
        }
    });
}

/// Đồng bộ tọa độ & kích thước khung Chat khớp vào phần bên phải cửa sổ chính (theo nấc thu gọn Sidebar)
fn sync_embedded_chat_bounds(app: &AppHandle, state: &Arc<WorkspaceState>) {
    let active_label_opt = state.active_chat_label.lock().ok().and_then(|g| g.clone());
    let modal_open = state
        .modal_overlay_open
        .lock()
        .map(|g| *g)
        .unwrap_or(false);
    let sidebar_logical_w = state
        .sidebar_logical_width
        .lock()
        .map(|g| *g)
        .unwrap_or(DEFAULT_SIDEBAR_LOGICAL_WIDTH);

    let Some(main_win) = app.get_webview_window("main") else {
        return;
    };

    // Đang mở modal / thu nhỏ cửa sổ chính / chưa chọn tài khoản -> ẩn hết cửa sổ chat
    if modal_open || main_win.is_minimized().unwrap_or(false) || active_label_opt.is_none() {
        hide_all_chat_windows_everywhere(app, state);
        return;
    }

    let Some(active_label) = active_label_opt else {
        return;
    };

    for (label, win) in app.webview_windows() {
        if label.starts_with("chat_")
            && label != active_label
            && win.is_visible().unwrap_or(false)
        {
            hide_chat_window_completely(&win);
        }
    }

    let Some(chat_win) = app.get_webview_window(&active_label) else {
        return;
    };

    if let (Ok(inner_size), Ok(scale)) = (main_win.inner_size(), main_win.scale_factor()) {
        let right_logical_w = state
            .right_inset_logical
            .lock()
            .map(|g| *g)
            .unwrap_or(0.0);
        let left_px = (sidebar_logical_w * scale).round() as u32;
        let right_px = (right_logical_w * scale).round() as u32;
        // Cửa sổ chat là CON của cửa sổ chính -> toạ độ tính theo vùng client của cha.
        let chat_x = left_px as i32;
        let chat_y = 0;
        let chat_w = inner_size
            .width
            .saturating_sub(left_px)
            .saturating_sub(right_px)
            .max(200);
        let chat_h = inner_size.height.max(200);

        show_chat_window_at_bounds(
            app,
            state,
            &active_label,
            &chat_win,
            chat_x,
            chat_y,
            chat_w,
            chat_h,
        );
    }
}

/// Đổi độ rộng Sidebar (310px đầy đủ / 68px chỉ icon) và cập nhật khung Chat ngay lập tức
#[tauri::command]
async fn set_sidebar_width(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    width: f64,
) -> Result<(), String> {
    if let Ok(mut guard) = state.sidebar_logical_width.lock() {
        *guard = width.clamp(28.0, 500.0);
    }
    sync_embedded_chat_bounds(&app, state.inner());
    Ok(())
}

/// Đặt vùng chừa hai bên cho khung Chat (thanh điều hướng có thể ở trái hoặc phải,
/// và khung tài khoản có thể bị ẩn hoàn toàn).
#[tauri::command]
async fn set_chat_insets(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    left: f64,
    right: f64,
) -> Result<(), String> {
    if let Ok(mut guard) = state.sidebar_logical_width.lock() {
        *guard = left.clamp(0.0, 2000.0);
    }
    if let Ok(mut guard) = state.right_inset_logical.lock() {
        *guard = right.clamp(0.0, 2000.0);
    }
    sync_embedded_chat_bounds(&app, state.inner());
    Ok(())
}

/// Chuyển tài khoản đang hiển thị ở khung Chat bên phải.
/// Cửa sổ của từng tài khoản được tạo một lần, giữ nguyên phiên đăng nhập, chỉ ẩn/hiện.
#[tauri::command]
async fn switch_active_chat_account(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    platform: String,
    url: String,
    profile_id: String,
    profile_name: Option<String>,
    sidebar_width: Option<f64>,
    web_config: Option<String>,
) -> Result<String, String> {
    require_main_window(&window)?;
    let _op_guard = state.window_op_lock.lock().map_err(|e| e.to_string())?;

    if let Some(w) = sidebar_width {
        if let Ok(mut guard) = state.sidebar_logical_width.lock() {
            // Cho phép 0: khi thanh điều hướng nằm bên phải (hoặc khung tài khoản bị ẩn)
            // thì khung chat phải bám sát mép trái cửa sổ, không chừa vệt trống.
            *guard = w.clamp(0.0, 2000.0);
        }
    }

    let target_label = make_window_label(&platform, &profile_id);

    if let Ok(mut guard) = state.active_chat_label.lock() {
        *guard = Some(target_label.clone());
    }
    if let Ok(mut m) = state.last_used.lock() {
        m.insert(target_label.clone(), current_epoch_ms());
    }
    if let Ok(mut lb) = state.last_bounds.lock() {
        *lb = None;
    }
    if let Ok(mut m) = state.label_profile.lock() {
        m.insert(target_label.clone(), profile_id.clone());
    }

    // Ẩn ngay các cửa sổ khác và cho chúng chạy tiết kiệm
    for (label, win) in app.webview_windows() {
        if label.starts_with("chat_") && label != target_label {
            hide_chat_window_completely(&win);
            set_webview_power(&win, state.should_sleep_hidden(&label), true);
        }
    }
    if let Some(win) = app.get_webview_window(&target_label) {
        set_webview_power(&win, false, false);
    }
    if let Ok(map) = state.created_hwnds.lock() {
        for (label, &raw_hwnd) in map.iter() {
            if label != &target_label && raw_hwnd != 0 {
                win32_hide_hwnd(raw_hwnd);
            }
        }
    }

    if app.get_webview_window(&target_label).is_none() {
        validate_profile_ref(&platform, &profile_id)?;
        let app_data_dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
        let profile_dir = app_data_dir
            .join("chat_profiles")
            .join(&platform)
            .join(&profile_id);
        fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

        let is_telegram =
            platform == "telegram" || url.to_ascii_lowercase().contains("telegram.org");
        if is_telegram {
            repair_telegram_profile_media_cache(&profile_dir);
        }

        let parsed_url = tauri::Url::parse(&url).map_err(|e| e.to_string())?;
        let user_agent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
        let display_name = profile_name.unwrap_or_else(|| profile_id.clone());
        let sidebar_logical_w = state
            .sidebar_logical_width
            .lock()
            .map(|g| *g)
            .unwrap_or(DEFAULT_SIDEBAR_LOGICAL_WIDTH);

        let mut init_logical_w = 960.0;
        let mut init_logical_h = 760.0;

        if let Some(main_win) = app.get_webview_window("main") {
            if let (Ok(inner_size), Ok(scale)) = (main_win.inner_size(), main_win.scale_factor()) {
                let right_logical_w = state
                    .right_inset_logical
                    .lock()
                    .map(|g| *g)
                    .unwrap_or(0.0);
                let left_px = (sidebar_logical_w * scale).round() as u32;
                let right_px = (right_logical_w * scale).round() as u32;
                let init_w = inner_size
                    .width
                    .saturating_sub(left_px)
                    .saturating_sub(right_px)
                    .max(200);
                let init_h = inner_size.height.max(200);
                init_logical_w = (init_w as f64 / scale).max(200.0);
                init_logical_h = (init_h as f64 / scale).max(200.0);
            }
        }

        let state_for_title = Arc::clone(state.inner());
        let platform_for_title = platform.clone();
        let profile_for_title = profile_id.clone();
        let label_for_title = target_label.clone();
        let expected_media_host = parsed_url.host_str().map(|h| h.to_string());
        let ipc_nonce = generate_ipc_nonce();
        if let Ok(mut nonces) = state.ipc_nonces.lock() {
            nonces.insert(target_label.clone(), ipc_nonce.clone());
        }

        // Luôn tạo cửa sổ ở trạng thái ẩn + tọa độ âm + nền tối để không nháy khung trắng
        // trong lúc WebView2 khởi tạo tiến trình con cho profile mới.
        let mut builder =
            WebviewWindowBuilder::new(&app, &target_label, WebviewUrl::External(parsed_url))
                .title(format!("{} — [{}]", display_name, platform.to_uppercase()))
                .position(-32000.0, -32000.0)
                .inner_size(init_logical_w, init_logical_h)
                .background_color(tauri::window::Color(7, 11, 20, 255))
                .decorations(false)
                .resizable(false)
                .skip_taskbar(true)
                .focused(false)
                .visible(false)
                .accept_first_mouse(true)
                .disable_drag_drop_handler()
                .enable_clipboard_access()
                .on_permission_request(move |webview, kind| match kind {
                    tauri::webview::PermissionKind::Microphone
                    | tauri::webview::PermissionKind::Camera => {
                        if let Ok(current_url) = webview.url() {
                            if is_trusted_media_origin(&current_url, expected_media_host.as_deref()) {
                                return tauri::webview::PermissionResponse::Default;
                            }
                        }
                        tauri::webview::PermissionResponse::Deny
                    }
                    _ => tauri::webview::PermissionResponse::Default,
                })
                .zoom_hotkeys_enabled(true)
                .on_document_title_changed(move |_win, title| {
                    if title.starts_with("__BCH_") {
                        state_for_title.handle_webview_title_ipc(
                            &title,
                            &label_for_title,
                            &platform_for_title,
                            &profile_for_title,
                        );
                    }
                })
                .on_new_window(|new_url, _features| {
                    let host = new_url.host_str().unwrap_or("").to_ascii_lowercase();
                    let is_auth_host = host.contains("facebook.com")
                        || host.contains("messenger.com")
                        || host.contains("accounts.google.com")
                        || host.contains("login.microsoftonline.com");
                    // Với luồng đăng nhập Messenger/Facebook, không mở trình duyệt ngoài (làm đứt phiên).
                    // Để site tự xử lý trong cùng WebView (redirect/popup nội bộ).
                    if is_auth_host {
                        return tauri::webview::NewWindowResponse::Deny;
                    }
                    if new_url.scheme() == "http" || new_url.scheme() == "https" {
                        #[cfg(target_os = "windows")]
                        {
                            let _ = std::process::Command::new("rundll32.exe")
                                .args(["url.dll,FileProtocolHandler", new_url.as_str()])
                                .spawn();
                        }
                    }
                    tauri::webview::NewWindowResponse::Deny
                })
                .data_directory(profile_dir);

        if !is_telegram {
            builder = builder.user_agent(user_agent);
        }

        // Cấu hình mạng riêng của profile (proxy + chống lộ IP thật).
        // Chromium gắn proxy ở mức environment, nên chỉ áp dụng được lúc tạo WebView.
        let mut profile_web: ProfileWebConfig = web_config
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default();
        if profile_web.proxy.is_usable() && profile_web.proxy.password.is_empty() {
            if let Ok(Some(saved_pass)) = secrets::get_password_from_dir(&app_data_dir, &profile_id) {
                profile_web.proxy.password = saved_pass;
            }
        }
        // Bật cờ tắt tracking prevention của WebView2: Messenger/Facebook và một số site
        // otherwise chặn cookie third-party, khiến phiên đăng nhập không được lưu.
        if let Some(main_win) = app.get_webview_window("main") {
            builder = builder.parent(&main_win).map_err(|e| e.to_string())?;
        }

        let mut extra_args = String::from("--disable-features=msTrackingPrevention,ThirdPartyStoragePartitioning,BlockThirdPartyCookies --disable-blink-features=AutomationControlled");
        match net::build_proxy_args(&target_label, &profile_web.proxy) {
            Ok(Some(proxy_args)) => {
                extra_args.push(' ');
                extra_args.push_str(&proxy_args);
            }
            Ok(None) => {}
            Err(err) => return Err(format!("Cấu hình proxy không hợp lệ: {err}")),
        }
        #[cfg(target_os = "windows")]
        {
            builder = builder.additional_browser_args(&extra_args);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = extra_args;
        }

        let notify_enabled = state.is_profile_notify_enabled(&profile_id);
        let script_platform = if is_telegram { "telegram" } else { platform.as_str() };
        // Cài đặt chung (Cài đặt > Riêng tư) cộng với cài đặt riêng của tài khoản.
        let (global_read, global_typing) =
            state.privacy_mode.lock().map(|g| *g).unwrap_or((false, false));
        let mut profile_privacy = profile_web.privacy.clone();
        profile_privacy.block_read_receipts |= global_read;
        profile_privacy.block_typing |= global_typing;
        let mut script = scripts::build_injection_script(
            script_platform,
            &profile_id,
            &ipc_nonce,
            notify_enabled,
            &profile_privacy,
        );
        if !script.is_empty() {
            script.push('\n');
        }
        script.push_str(&bridge::shim_script(script_platform, &profile_id));
        builder = builder.initialization_script(script);

        let built_win = match builder.build() {
            Ok(win) => win,
            Err(err) => {
                net::release_relay(&target_label);
                eprintln!("[chat-window] tạo cửa sổ lỗi: {err}");
                return Err(err.to_string());
            }
        };
        bridge::attach(
            &built_win,
            app.clone(),
            script_platform.to_string(),
            profile_id.clone(),
        );
        attach_download_handler(
            &built_win,
            app.clone(),
            Arc::clone(state.inner()),
            script_platform.to_string(),
            display_name.clone(),
            profile_id.clone(),
        );

        #[cfg(target_os = "windows")]
        if let Ok(hwnd) = built_win.hwnd() {
            let raw_hwnd = hwnd.0 as isize;
            let parent_hwnd = app
                .get_webview_window("main")
                .and_then(|w| w.hwnd().ok())
                .map(|h| h.0 as isize)
                .unwrap_or(0);
            win32_allow_drag_drop_messages(raw_hwnd);
            win32_hide_hwnd(raw_hwnd);
            // Gắn thành cửa sổ CON thật sự để không nổi lên trên app khác và bị cắt theo cửa sổ chính.
            win32_attach_as_child(raw_hwnd, parent_hwnd);
            if let Ok(mut map) = state.created_hwnds.lock() {
                map.insert(target_label.clone(), raw_hwnd);
            }
        }

        if state
            .modal_overlay_open
            .lock()
            .map(|g| *g)
            .unwrap_or(false)
        {
            hide_chat_window_completely(&built_win);
        }
    }

    sync_embedded_chat_bounds(&app, state.inner());
    // Giữ số WebView trong giới hạn RAM cho phép (mặc định 3)
    evict_idle_webviews(&app, state.inner());
    Ok("switched".to_string())
}

/// Danh sách profile có WebView đang tồn tại (kể cả đang ẩn/chạy nền).
#[tauri::command]
async fn list_running_chat_profiles(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
) -> Result<Vec<String>, String> {
    let active_label = state
        .active_chat_label
        .lock()
        .map(|g| g.clone())
        .unwrap_or(None);
    let last_used = state
        .last_used
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default();
    let profile_by_label = state
        .label_profile
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default();

    let mut rows: Vec<(u64, String)> = app
        .webview_windows()
        .keys()
        .filter(|label| label.starts_with("chat_"))
        .filter_map(|label| {
            profile_by_label.get(label).map(|profile_id| {
                let score = if active_label.as_deref() == Some(label.as_str()) {
                    u64::MAX
                } else {
                    last_used.get(label).copied().unwrap_or(0)
                };
                (score, profile_id.clone())
            })
        })
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    rows.dedup_by(|a, b| a.1 == b.1);
    Ok(rows.into_iter().map(|(_, profile_id)| profile_id).collect())
}

#[tauri::command]
async fn open_chat_window(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    platform: String,
    url: String,
    profile_id: String,
    profile_name: Option<String>,
    web_config: Option<String>,
) -> Result<String, String> {
    switch_active_chat_account(
        window,
        app,
        state,
        platform,
        url,
        profile_id,
        profile_name,
        None,
        web_config,
    )
    .await
}

#[tauri::command]
async fn toggle_chat_window(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    platform: String,
    profile_id: String,
    url: String,
    profile_name: Option<String>,
    web_config: Option<String>,
) -> Result<String, String> {
    switch_active_chat_account(
        window,
        app,
        state,
        platform,
        url,
        profile_id,
        profile_name,
        None,
        web_config,
    )
    .await
}

/// Bật/tắt chế độ phủ modal: ẩn toàn bộ WebView con để modal React hiển thị đè lên
#[tauri::command]
async fn set_modal_overlay_mode(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    open: bool,
) -> Result<(), String> {
    let prev = state
        .modal_overlay_open
        .lock()
        .map(|g| *g)
        .unwrap_or(false);
    if prev == open {
        return Ok(());
    }
    if let Ok(mut guard) = state.modal_overlay_open.lock() {
        *guard = open;
    }
    if let Ok(mut lb) = state.last_bounds.lock() {
        *lb = None;
    }
    if open {
        hide_all_chat_windows_everywhere(&app, state.inner());
        if let Some(main_win) = app.get_webview_window("main") {
            let _ = main_win.set_focus();
        }
    } else {
        sync_embedded_chat_bounds(&app, state.inner());
    }
    Ok(())
}

#[tauri::command]
async fn reload_chat_account(
    app: AppHandle,
    platform: String,
    profile_id: String,
) -> Result<(), String> {
    let label = make_window_label(&platform, &profile_id);
    if let Some(win) = app.get_webview_window(&label) {
        if platform == "telegram" {
            let _ = win.eval(
                r#"
                (function() {
                    try {
                        if (window.caches && typeof window.caches.keys === 'function') {
                            window.caches.keys().then(function(names) {
                                Promise.all(names.map(function(n) { return window.caches.delete(n); }))
                                    .finally(function() { window.location.reload(); });
                            }).catch(function() { window.location.reload(); });
                            return;
                        }
                    } catch (e) {}
                    window.location.reload();
                })();
                "#,
            );
        } else {
            let _ = win.eval("window.location.reload();");
        }
    }
    Ok(())
}

#[tauri::command]
async fn close_chat_window(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    platform: String,
    profile_id: String,
) -> Result<String, String> {
    let _op_guard = state.window_op_lock.lock().map_err(|e| e.to_string())?;
    let label = make_window_label(&platform, &profile_id);
    if let Ok(mut guard) = state.active_chat_label.lock() {
        if guard.as_deref() == Some(label.as_str()) {
            *guard = None;
        }
    }
    if let Ok(mut lb) = state.last_bounds.lock() {
        *lb = None;
    }
    if let Ok(mut map) = state.created_hwnds.lock() {
        if let Some(raw_hwnd) = map.remove(&label) {
            win32_hide_hwnd(raw_hwnd);
        }
    }
    if let Ok(mut m) = state.last_used.lock() {
        m.remove(&label);
    }
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.close();
    }
    net::release_relay(&label);
    Ok("closed".to_string())
}

/// Ghi bản sao lưu workspace ra `workspace_snapshot.json` (có khóa ghi + bản `.bak`).
#[tauri::command]
async fn save_workspace_snapshot(
    window: tauri::WebviewWindow,
    app: AppHandle,
    payload: String,
) -> Result<(), String> {
    require_main_window(&window)?;
    let base = snapshot::app_data_dir_or_err(&app)?;
    snapshot::save_snapshot_to_dir(&base, &payload)
}

/// Đọc bản sao lưu workspace (tự động khôi phục từ `.bak` nếu tệp chính bị hỏng).
#[tauri::command]
async fn load_workspace_snapshot(
    window: tauri::WebviewWindow,
    app: AppHandle,
) -> Result<snapshot::SnapshotLoadResult, String> {
    require_main_window(&window)?;
    let base = snapshot::app_data_dir_or_err(&app)?;
    snapshot::load_snapshot_from_dir(&base)
}

#[tauri::command]
async fn set_profile_proxy_password(
    window: tauri::WebviewWindow,
    app: AppHandle,
    profile_id: String,
    password: String,
) -> Result<(), String> {
    require_main_window(&window)?;
    let base = secrets::app_dir(&app)?;
    secrets::set_password_in_dir(&base, &profile_id, &password)
}

#[tauri::command]
async fn get_profile_proxy_password(
    window: tauri::WebviewWindow,
    app: AppHandle,
    profile_id: String,
) -> Result<String, String> {
    require_main_window(&window)?;
    let base = secrets::app_dir(&app)?;
    Ok(secrets::get_password_from_dir(&base, &profile_id)?.unwrap_or_default())
}

/// Kiểm tra proxy của profile: kết nối tới `api.ipify.org` qua proxy và trả về IP công khai.
#[tauri::command]
async fn test_profile_proxy(
    window: tauri::WebviewWindow,
    app: AppHandle,
    web_config: String,
    profile_id: Option<String>,
) -> Result<net::ProxyTestResult, String> {
    require_main_window(&window)?;
    let mut cfg: ProfileWebConfig =
        serde_json::from_str(&web_config).map_err(|e| format!("Cấu hình không hợp lệ: {e}"))?;
    if cfg.proxy.password.is_empty() {
        if let Some(pid) = profile_id.as_deref().filter(|s| !s.is_empty()) {
            if let Ok(base) = secrets::app_dir(&app) {
                if let Ok(Some(saved)) = secrets::get_password_from_dir(&base, pid) {
                    cfg.proxy.password = saved;
                }
            }
        }
    }
    tauri::async_runtime::spawn_blocking(move || net::test_proxy(&cfg.proxy))
        .await
        .map_err(|e| e.to_string())
}

/// Gửi lệnh ping qua bridge v2 vào khung chat đang mở (kết quả về qua event `bch-bridge-message`).
#[tauri::command]
async fn bch_bridge_ping(
    window: tauri::WebviewWindow,
    app: AppHandle,
    platform: String,
    profile_id: String,
) -> Result<(), String> {
    require_main_window(&window)?;
    let label = make_window_label(&platform, &profile_id);
    let Some(win) = app.get_webview_window(&label) else {
        return Err("Khung chat chưa mở — hãy chọn tài khoản này trước khi kiểm tra".to_string());
    };
    win.eval("try { window.__BCH_BRIDGE__ && window.__BCH_BRIDGE__.ping(); } catch (e) {}")
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Liệt kê mọi profile đang có trên đĩa dưới dạng `<platform>/<profile_id>`.
/// Dùng để khôi phục tài khoản bị mất khỏi danh sách nhưng dữ liệu vẫn còn.
#[tauri::command]
async fn list_profile_dirs(
    window: tauri::WebviewWindow,
    app: AppHandle,
) -> Result<Vec<String>, String> {
    require_main_window(&window)?;
    let base = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let root = base.join("chat_profiles");
    let mut out: Vec<String> = Vec::new();

    let Ok(platforms) = fs::read_dir(&root) else {
        return Ok(out);
    };
    for platform_entry in platforms.flatten() {
        if !platform_entry.path().is_dir() {
            continue;
        }
        let platform = platform_entry.file_name().to_string_lossy().to_string();
        let Ok(profiles) = fs::read_dir(platform_entry.path()) else {
            continue;
        };
        for profile_entry in profiles.flatten() {
            if profile_entry.path().is_dir() {
                let id = profile_entry.file_name().to_string_lossy().to_string();
                out.push(format!("{}/{}", platform, id));
            }
        }
    }
    Ok(out)
}

/// Xóa sạch một tài khoản: đóng cửa sổ và xóa toàn bộ thư mục phiên đăng nhập
/// `chat_profiles/<platform>/<profile_id>` (chờ WebView2 nhả khóa tệp và trả về kết quả thật).
#[tauri::command]
async fn delete_chat_profile_completely(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    platform: String,
    profile_id: String,
) -> Result<String, String> {
    require_main_window(&window)?;
    validate_profile_ref(&platform, &profile_id)?;
    {
        let _op_guard = state.window_op_lock.lock().map_err(|e| e.to_string())?;
        let label = make_window_label(&platform, &profile_id);

        if let Ok(mut guard) = state.active_chat_label.lock() {
            if guard.as_deref() == Some(label.as_str()) {
                *guard = None;
            }
        }
        if let Ok(mut lb) = state.last_bounds.lock() {
            *lb = None;
        }
        if let Ok(mut map) = state.created_hwnds.lock() {
            if let Some(raw_hwnd) = map.remove(&label) {
                win32_hide_hwnd(raw_hwnd);
            }
        }
        if let Ok(mut nonces) = state.ipc_nonces.lock() {
            nonces.remove(&label);
        }
        if let Ok(mut lp) = state.label_profile.lock() {
            lp.remove(&label);
        }
        if let Ok(mut lu) = state.last_used.lock() {
            lu.remove(&label);
        }
        if let Some(win) = app.get_webview_window(&label) {
            hide_chat_window_completely(&win);
            let _ = win.close();
        }
        net::release_relay(&label);
    }

    bridge::delete_store_for_profile(&app, &platform, &profile_id);
    if let Ok(base) = secrets::app_dir(&app) {
        let _ = secrets::set_password_in_dir(&base, &profile_id, "");
    }

    let app_data_dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let profile_dir = app_data_dir
        .join("chat_profiles")
        .join(&platform)
        .join(&profile_id);

    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let mut last_err = String::new();
        for _ in 0..15 {
            if !profile_dir.exists() {
                return Ok(());
            }
            match fs::remove_dir_all(&profile_dir) {
                Ok(()) => return Ok(()),
                Err(err) => last_err = err.to_string(),
            }
            thread::sleep(Duration::from_millis(300));
        }
        if profile_dir.exists() {
            Err(format!(
                "Chưa xóa hết thư mục phiên đăng nhập do tệp đang bị khóa ({last_err}). Hãy thử lại sau vài giây."
            ))
        } else {
            Ok(())
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok("Đã xóa toàn bộ dữ liệu đăng nhập của tài khoản".to_string())
}

#[tauri::command]
async fn set_workspace_always_on_top(
    app: AppHandle,
    always_on_top: bool,
) -> Result<(), String> {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.set_always_on_top(always_on_top);
    }
    Ok(())
}

#[tauri::command]
async fn set_chat_always_on_top(app: AppHandle, always_on_top: bool) -> Result<(), String> {
    set_workspace_always_on_top(app, always_on_top).await
}

/// Đặt số WebView tối đa được giữ chạy (0 = không giới hạn). Đóng ngay các WebView ít dùng nhất.
/// Hiện cửa sổ chính khi React đã render xong (tránh khung trắng lúc khởi động).
#[tauri::command]
async fn show_main_window(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
) -> Result<(), String> {
    reveal_main_window(&app, state.inner());
    Ok(())
}

/// Hiện lại cửa sổ chính (từ khay / thông báo) và đặt lại khung chat đang chọn:
/// lúc thu xuống khay mọi cửa sổ chat đã bị ẩn và không có sự kiện Resized nào kéo chúng lên lại.
fn reveal_main_window(app: &AppHandle, state: &Arc<WorkspaceState>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let _ = win.show();
    if win.is_minimized().unwrap_or(false) {
        let _ = win.unminimize();
    }
    let _ = win.set_focus();
    if let Ok(mut lb) = state.last_bounds.lock() {
        *lb = None;
    }
    let active = state.active_chat_label.lock().ok().and_then(|g| g.clone());
    if let Some(chat_win) = active.and_then(|label| app.get_webview_window(&label)) {
        // Nếu WebView đang ở trạng thái suspend/low-visibility từ trước khi thu xuống khay,
        // chỉ SetWindowPos/ShowWindow sẽ hiện một bề mặt trống cho tới khi chọn profile khác.
        set_webview_power(&chat_win, false, false);
    }
    sync_embedded_chat_bounds(app, state);

    // Cửa sổ chính vừa hiện lại có thể chưa ổn định kích thước/tiêu điểm, và WebView2 của khung
    // chat có thể còn giữ bề mặt trống từ lúc cha bị ẩn: đặt lại vài lần và ép vẽ lại.
    let app_clone = app.clone();
    let state_clone = Arc::clone(state);
    std::thread::spawn(move || {
        for delay_ms in [150u64, 450, 1200] {
            std::thread::sleep(Duration::from_millis(delay_ms));
            let visible = app_clone
                .get_webview_window("main")
                .and_then(|w| w.is_visible().ok())
                .unwrap_or(false);
            if !visible {
                return;
            }
            let active = state_clone.active_chat_label.lock().ok().and_then(|g| g.clone());
            if let Some(win) = active.and_then(|l| app_clone.get_webview_window(&l)) {
                set_webview_power(&win, false, false);
                repaint_webview(&win);
            }
            if let Ok(mut lb) = state_clone.last_bounds.lock() {
                *lb = None;
            }
            sync_embedded_chat_bounds(&app_clone, &state_clone);
        }
    });
}

#[tauri::command]
async fn set_sleep_hidden_profiles(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    enabled: bool,
) -> Result<(), String> {
    if let Ok(mut guard) = state.sleep_hidden_profiles.lock() {
        *guard = enabled;
    }
    let active = state.active_chat_label.lock().ok().and_then(|g| g.clone());
    for (label, win) in app.webview_windows() {
        if label.starts_with("chat_") && Some(&label) != active.as_ref() {
            set_webview_power(&win, state.should_sleep_hidden(&label), true);
        }
    }
    Ok(())
}

#[tauri::command]
async fn set_max_live_webviews(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    max_live: usize,
) -> Result<(), String> {
    if let Ok(mut guard) = state.max_live_webviews.lock() {
        *guard = max_live.min(20);
    }
    evict_idle_webviews(&app, state.inner());
    Ok(())
}

/// Bật/tắt thông báo cho một tài khoản: lưu vào state và cập nhật ngay script đang chạy trong WebView.
#[tauri::command]
async fn set_profile_notifications_enabled(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    platform: String,
    profile_id: String,
    enabled: bool,
) -> Result<(), String> {
    if let Ok(mut map) = state.profile_notify_enabled.lock() {
        map.insert(profile_id.clone(), enabled);
    }
    let label = make_window_label(&platform, &profile_id);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.eval(&format!(
            "window.__BCH_SET_NOTIFY_ENABLED__ && window.__BCH_SET_NOTIFY_ENABLED__({});",
            enabled
        ));
        let active = state.active_chat_label.lock().ok().and_then(|g| g.clone());
        if active.as_deref() != Some(label.as_str()) {
            set_webview_power(&win, state.should_sleep_hidden(&label), true);
        }
    }
    Ok(())
}

/// Thông tin thư mục tải hiện tại để hiển thị trong Cài đặt.
#[tauri::command]
async fn get_download_dir(app: AppHandle) -> Result<DownloadDirInfo, String> {
    let base = download_base_dir(&app);
    let effective = app_download_dir_path(&app);
    Ok(DownloadDirInfo {
        base: base.to_string_lossy().to_string(),
        effective: effective.to_string_lossy().to_string(),
    })
}

/// Mở hộp thoại chọn thư mục gốc. File thực tế vẫn nằm trong
/// thư mục con `Henry Chat Pro` bên dưới thư mục đã chọn.
#[cfg(target_os = "windows")]
#[tauri::command]
async fn pick_download_dir(window: tauri::WebviewWindow, app: AppHandle) -> Result<Option<DownloadDirInfo>, String> {
    require_main_window(&window)?;
    let initial = download_base_dir(&app);
    let parent = app.get_webview_window("main");
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new().set_directory(&initial);
        if let Some(parent) = parent.as_ref() {
            dialog = dialog.set_parent(parent);
        }
        dialog.pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(dir) = picked else {
        return Ok(None);
    };

    let previous = custom_download_dir().lock().ok().and_then(|g| g.clone());
    if let Ok(mut guard) = custom_download_dir().lock() {
        *guard = Some(dir);
    }
    if let Err(err) = app_download_dir(&app).and_then(|_| save_download_dir_setting(&app)) {
        if let Ok(mut guard) = custom_download_dir().lock() {
            *guard = previous;
        }
        return Err(err);
    }
    Ok(Some(get_download_dir(app).await?))
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
async fn pick_download_dir(window: tauri::WebviewWindow, _app: AppHandle) -> Result<Option<DownloadDirInfo>, String> {
    require_main_window(&window)?;
    Err("Chọn thư mục tải hiện chỉ hỗ trợ trên Windows".to_string())
}

/// Quay về mặc định `<Downloads>/Henry Chat Pro`.
#[tauri::command]
async fn reset_download_dir(window: tauri::WebviewWindow, app: AppHandle) -> Result<DownloadDirInfo, String> {
    require_main_window(&window)?;
    let previous = custom_download_dir().lock().ok().and_then(|g| g.clone());
    if let Ok(mut guard) = custom_download_dir().lock() {
        *guard = None;
    }
    if let Err(err) = app_download_dir(&app).and_then(|_| save_download_dir_setting(&app)) {
        if let Ok(mut guard) = custom_download_dir().lock() {
            *guard = previous;
        }
        return Err(err);
    }
    get_download_dir(app).await
}

#[tauri::command]
async fn open_download_dir(window: tauri::WebviewWindow, app: AppHandle) -> Result<String, String> {
    require_main_window(&window)?;
    #[cfg(target_os = "windows")]
    {
        let dir = app_download_dir(&app)?;
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(dir.to_string_lossy().to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Err("Chỉ hỗ trợ mở thư mục trên Windows".to_string())
    }
}

#[tauri::command]
async fn open_app_data_folder(window: tauri::WebviewWindow, app: AppHandle) -> Result<String, String> {
    require_main_window(&window)?;
    if let Ok(dir) = app.path().app_local_data_dir() {
        let _ = fs::create_dir_all(&dir);
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
        }
        Ok(dir.to_string_lossy().to_string())
    } else {
        Err("Không tìm thấy thư mục dữ liệu ứng dụng".to_string())
    }
}

/// Mở URL bằng trình duyệt hệ thống (dự phòng khi một website chặn nhúng / cần đăng nhập khác).
#[tauri::command]
async fn open_system_browser(window: tauri::WebviewWindow, url: String) -> Result<(), String> {
    require_main_window(&window)?;
    // Chỉ mở liên kết web: `rundll32 url.dll` chạy được cả `file:`, đường dẫn .exe, giao thức lạ.
    let parsed = tauri::Url::parse(url.trim()).map_err(|_| "Liên kết không hợp lệ".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("Chỉ mở được liên kết http/https".to_string());
    }
    let safe_url = parsed.to_string();
    #[cfg(target_os = "windows")]
    {
        // Dùng rundll32 thay vì `cmd /c start` vì cmd.exe cắt URL tại dấu `&`
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &safe_url])
            .spawn()
            .map_err(|e| format!("Không mở được trình duyệt: {e}"))?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = safe_url;
    }
    Ok(())
}

/// Thoát ứng dụng sau khi đóng toàn bộ WebView con (giải phóng tiến trình WebView2 sạch sẽ).
#[tauri::command]
async fn confirm_and_exit_app(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
) -> Result<(), String> {
    require_main_window(&window)?;
    exit_app_gracefully(&app, state.inner());
    Ok(())
}

fn exit_app_gracefully(app: &AppHandle, state: &Arc<WorkspaceState>) {
    if let Ok(mut guard) = state.allow_exit.lock() {
        if *guard {
            return;
        }
        *guard = true;
    }
    // Ẩn cửa sổ trước khi đóng WebView con để không lộ khung trắng trong lúc teardown.
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }
    hide_all_chat_windows_everywhere(app, state);
    for (label, win) in app.webview_windows() {
        if label != "main" {
            let _ = win.close();
        }
    }
    // Chờ WebView2 ghi cookie/localStorage xuống đĩa rồi mới thoát.
    // Thoát ngay lập tức có thể làm mất phiên đăng nhập (đặc biệt Messenger).
    let app_for_exit = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        app_for_exit.exit(0);
    });
}

#[derive(serde::Deserialize)]
pub struct TrayProfileInput {
    pub id: String,
    pub name: String,
    pub platform_name: String,
}

/// Cập nhật chế độ "thu xuống khay khi đóng".
#[tauri::command]
async fn set_minimize_to_tray(
    state: State<'_, Arc<WorkspaceState>>,
    enabled: bool,
) -> Result<(), String> {
    if let Ok(mut g) = state.minimize_to_tray.lock() {
        *g = enabled;
    }
    Ok(())
}

/// Cập nhật danh sách profile trong menu khay (gọi từ frontend khi accounts thay đổi).
#[tauri::command]
async fn update_tray_profiles(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    profiles: Vec<TrayProfileInput>,
) -> Result<(), String> {
    let list: Vec<(String, String, String)> =
        profiles.into_iter().map(|p| (p.id, p.name, p.platform_name)).collect();
    if let Ok(mut g) = state.tray_profiles.lock() {
        *g = list;
    }
    rebuild_tray_menu(&app, &state);
    Ok(())
}

/// Ẩn toàn bộ cửa sổ xuống khay (gọi khi bấm đóng và chế độ tray bật).
#[tauri::command]
async fn hide_to_tray(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
) -> Result<(), String> {
    hide_all_chat_windows_everywhere(&app, state.inner());
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.hide();
    }
    Ok(())
}

/// Cập nhật chế độ riêng tư (chặn đã đọc/đang gõ) cho tất cả WebView đang chạy.
#[tauri::command]
async fn set_privacy_mode(
    app: AppHandle,
    state: State<'_, Arc<WorkspaceState>>,
    block_read_receipts: bool,
    block_typing: bool,
) -> Result<(), String> {
    if let Ok(mut g) = state.privacy_mode.lock() {
        *g = (block_read_receipts, block_typing);
    }
    let js = format!(
        "window.__BCH_PRIVACY__ = {{ enabled: {}, read: {}, typing: {} }}; try {{ sessionStorage.setItem('__bch_privacy', JSON.stringify(window.__BCH_PRIVACY__)); }} catch (e) {{}}",
        block_read_receipts || block_typing,
        block_read_receipts,
        block_typing
    );
    for (label, win) in app.webview_windows() {
        if label.starts_with("chat_") {
            let _ = win.eval(&js);
        }
    }
    Ok(())
}

fn rebuild_tray_menu(app: &AppHandle, state: &Arc<WorkspaceState>) {
    let tray = match app.tray_by_id("main-tray") {
        Some(t) => t,
        None => return,
    };
    let profiles = state.tray_profiles.lock().ok().map(|g| g.clone()).unwrap_or_default();

    let mut menu = tauri::menu::MenuBuilder::new(app);
    let open_item = tauri::menu::MenuItemBuilder::with_id("open", "Mở Henry Chat Pro").build(app);
    if let Ok(i) = open_item { let _ = menu = menu.item(&i); }

    // Submenu chọn tài khoản
    if !profiles.is_empty() {
        let mut sub = tauri::menu::SubmenuBuilder::new(app, "Chọn tài khoản");
        for (id, name, plat) in profiles.iter() {
            let label = format!("{} — {}", name, plat);
            if let Ok(i) = tauri::menu::MenuItemBuilder::with_id(format!("profile:{}", id), label).build(app) {
                let _ = sub = sub.item(&i);
            }
        }
        if let Ok(s) = sub.build() {
            let _ = menu = menu.item(&s);
        }
    }

    if let Ok(sep) = tauri::menu::PredefinedMenuItem::separator(app) {
        let _ = menu = menu.item(&sep);
    }
    if let Ok(i) = tauri::menu::MenuItemBuilder::with_id("quit", "Thoát").build(app) {
        let _ = menu = menu.item(&i);
    }

    if let Ok(m) = menu.build() {
        let _ = tray.set_menu(Some(m));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    if portable::handle_args() {
        return;
    }

    let mut context = tauri::generate_context!();
    if let Some(directory) = portable::data_dir() {
        use tauri::utils::config::AppDirectoriesOverride;
        context.config_mut().app.app_directories_override =
            Some(AppDirectoriesOverride::Root(directory));
    }
    let workspace = Arc::new(WorkspaceState::new());

    let state_for_setup = Arc::clone(&workspace);
    let state_for_event = Arc::clone(&workspace);

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Arc::clone(&workspace))
        .manage(popup::PopupState::default())
        .manage(update::UpdateState::default())
        .setup(move |app| {
            load_download_dir_setting(app.handle());
            if let Ok(mut guard) = state_for_setup.app_handle.lock() {
                *guard = Some(app.handle().clone());
            }

            // Tạo icon khay hệ thống
            let tray_icon = app.default_window_icon().cloned();
            let mut tray_builder = tauri::tray::TrayIconBuilder::with_id("main-tray")
                .tooltip("Henry Chat Pro");
            if let Some(icon) = tray_icon {
                tray_builder = tray_builder.icon(icon);
            }
            let state_for_tray = Arc::clone(&state_for_setup);
            let state_for_menu = Arc::clone(&state_for_setup);
            let state_for_click = Arc::clone(&state_for_setup);
            let app_for_tray = app.handle().clone();
            let tray = tray_builder
                .show_menu_on_left_click(false)
                .on_tray_icon_event(move |tray, event| {
                    match event {
                        tauri::tray::TrayIconEvent::Click {
                            button: tauri::tray::MouseButton::Left,
                            button_state: tauri::tray::MouseButtonState::Up,
                            ..
                        } => {
                            reveal_main_window(tray.app_handle(), &state_for_click);
                        }
                        tauri::tray::TrayIconEvent::DoubleClick {
                            button: tauri::tray::MouseButton::Left,
                            ..
                        } => {
                            reveal_main_window(tray.app_handle(), &state_for_click);
                        }
                        _ => {}
                    }
                })
                .on_menu_event(move |app, event| {
                    let id = event.id.as_ref();
                    match id {
                        "open" => reveal_main_window(app, &state_for_menu),
                        "quit" => {
                            if let Some(main) = app.get_webview_window("main") {
                                let _ = main.hide();
                            }
                            for (label, win) in app.webview_windows() {
                                if label != "main" {
                                    let _ = win.close();
                                }
                            }
                            let app_for_exit = app.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_millis(1200));
                                app_for_exit.exit(0);
                            });
                        }
                        other if other.starts_with("profile:") => {
                            let pid = other.trim_start_matches("profile:");
                            let _ = app.emit_to("main", "bch-tray-select-profile", pid.to_string());
                            reveal_main_window(app, &state_for_menu);
                        }
                        _ => {}
                    }
                })
                .build(app);
            if tray.is_ok() {
                rebuild_tray_menu(&app_for_tray, &state_for_tray);
            }

            // Dọn WebView ít dùng định kỳ (phòng khi giới hạn bị hạ xuống hoặc app chạy lâu)
            let evict_state = Arc::clone(&state_for_setup);
            let evict_app = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(60));
                evict_idle_webviews(&evict_app, &evict_state);
            });

            if let Some(main_win) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = main_win.hwnd() {
                    win32_allow_drag_drop_messages(hwnd.0 as isize);
                }
                let _ = main_win.set_size(Size::Logical(LogicalSize {
                    width: 1280.0,
                    height: 800.0,
                }));
                let _ = main_win.center();

                // Cửa sổ tạo với visible=false: chỉ hiện khi giao diện đã vẽ xong
                // (tránh khung trắng của WebView2 lúc khởi động). Nếu frontend không gọi
                // kịp thì vẫn tự hiện sau 4 giây để không bị "mất cửa sổ".
                let fallback_win = main_win.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(4));
                    if !fallback_win.is_visible().unwrap_or(true) {
                        let _ = fallback_win.show();
                    }
                    if fallback_win.is_minimized().unwrap_or(false) {
                        let _ = fallback_win.unminimize();
                    }
                    let _ = fallback_win.set_focus();
                });
            }
            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::Moved(_)
                    | WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. } => {
                        sync_embedded_chat_bounds(window.app_handle(), &state_for_event);
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        let minimize = state_for_event
                            .minimize_to_tray
                            .lock()
                            .map(|g| *g)
                            .unwrap_or(true);
                        if minimize {
                            // Thu xuống khay thay vì thoát
                            api.prevent_close();
                            hide_all_chat_windows_everywhere(
                                window.app_handle(),
                                &state_for_event,
                            );
                            let _ = window.hide();
                        } else {
                            // Thoát hẳn: đóng WebView con rồi chờ WebView2 ghi phiên đăng nhập xuống đĩa.
                            api.prevent_close();
                            exit_app_gracefully(window.app_handle(), &state_for_event);
                        }
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            set_sidebar_width,
            set_chat_insets,
            switch_active_chat_account,
            list_running_chat_profiles,
            open_chat_window,
            toggle_chat_window,
            set_modal_overlay_mode,
            reload_chat_account,
            close_chat_window,
            delete_chat_profile_completely,
            set_workspace_always_on_top,
            set_chat_always_on_top,
            show_main_window,
            set_max_live_webviews,
            set_sleep_hidden_profiles,
            set_profile_notifications_enabled,
            popup::set_message_popups,
            popup::show_message_popup,
            popup::get_message_popup,
            popup::reveal_message_popup,
            popup::dismiss_message_popup,
            popup::open_popup_profile,
            update::install_available_update,
            get_download_dir,
            pick_download_dir,
            reset_download_dir,
            open_download_dir,
            open_app_data_folder,
            list_profile_dirs,
            test_profile_proxy,
            bch_bridge_ping,
            set_minimize_to_tray,
            update_tray_profiles,
            hide_to_tray,
            set_privacy_mode,
            save_workspace_snapshot,
            load_workspace_snapshot,
            set_profile_proxy_password,
            get_profile_proxy_password,
            open_system_browser,
            confirm_and_exit_app
        ])
        .run(context)
        .expect("Lỗi chạy ứng dụng Tauri");
}
