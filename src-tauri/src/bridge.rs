//! Bridge v2: kênh nhắn tin hai chiều giữa trang web (Zalo/Messenger/…) và app.
//!
//! Khác với bridge cũ (nhồi JSON vào `document.title`, giới hạn ~3.4KB và bị
//! site ghi đè), bridge v2 dùng `chrome.webview.postMessage` của WebView2:
//! không giới hạn kích thước thực tế, không phụ thuộc title, và trang web không
//! cần quyền Tauri. Đây là nền tảng cho kho mật khẩu (P3) và tiện ích (P4).
//!
//! Danh sách lệnh hỗ trợ (JSON body):
//!   {"id":"..","op":"ping"}
//!   {"id":"..","op":"storage:get","key":".."}
//!   {"id":"..","op":"storage:set","key":"..","value":".."}
//!   {"id":"..","op":"storage:remove","key":".."}
//!   {"id":"..","op":"addons:list"}
//!   {"op":"shortcut","action":"next|prev|open:N"}

use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

const MAX_RAW_BYTES: usize = 64 * 1024;
const MAX_VALUE_BYTES: usize = 32 * 1024;
const MAX_STORE_KEYS: usize = 256;

fn store_dir_in(base: &std::path::Path, platform: &str, profile_id: &str) -> PathBuf {
    let safe = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect()
    };
    base.join("bridge_store").join(safe(platform)).join(safe(profile_id))
}

fn store_dir(app: &AppHandle, platform: &str, profile_id: &str) -> Option<PathBuf> {
    let base = app.path().app_local_data_dir().ok()?;
    Some(store_dir_in(&base, platform, profile_id))
}

pub fn delete_store_for_profile(app: &AppHandle, platform: &str, profile_id: &str) {
    if let Some(dir) = store_dir(app, platform, profile_id) {
        if dir.is_dir() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn load_store(dir: &std::path::Path) -> Value {
    let path = dir.join("store.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| json!({}))
}

fn save_store(dir: &std::path::Path, value: &Value) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    if let Ok(text) = serde_json::to_string(value) {
        let tmp = dir.join(format!("store.{}.tmp", std::process::id()));
        if fs::write(&tmp, text).is_ok() {
            if fs::rename(&tmp, dir.join("store.json")).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        }
    }
}

fn handle_message_in(
    store_root: Option<&std::path::Path>,
    app: Option<&AppHandle>,
    platform: &str,
    profile_id: &str,
    raw: &str,
) -> Option<String> {
    if raw.len() > MAX_RAW_BYTES {
        return Some(json!({ "ok": false, "error": "Thông điệp quá lớn" }).to_string());
    }
    let parsed: Value = serde_json::from_str(raw).ok()?;
    let op = parsed.get("op").and_then(|v| v.as_str()).unwrap_or("");
    let id = parsed.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if op.is_empty() {
        return None;
    }

    if op == "shortcut" {
        let action = parsed.get("action").and_then(|v| v.as_str()).unwrap_or("");
        let allowed = action == "next"
            || action == "prev"
            || (action.starts_with("open:")
                && action[5..].parse::<usize>().map(|n| (1..=9).contains(&n)).unwrap_or(false));
        if allowed {
            if let Some(app) = app {
                let _ = app.emit_to(
                    "main",
                    "bch-profile-shortcut",
                    json!({ "action": action, "profile_id": profile_id }),
                );
            }
        }
        return None;
    }

    let reply = match op {
        "ping" => json!({
            "ok": true,
            "op": op,
            "data": {
                "platform": platform,
                "profile_id": profile_id,
                "bridge": 2,
                "app": "henry-chat-pro",
                "ts": crate::current_epoch_ms(),
            }
        }),
        "storage:get" => {
            let key = parsed.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let value = store_root
                .map(|root| load_store(&store_dir_in(root, platform, profile_id)))
                .and_then(|store| store.get(key).cloned())
                .unwrap_or(Value::Null);
            json!({ "ok": true, "op": op, "data": value })
        }
        "storage:set" => {
            let key = parsed.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let value = parsed.get("value").cloned().unwrap_or(Value::Null);
            let value_len = serde_json::to_string(&value).map(|s| s.len()).unwrap_or(usize::MAX);
            if key.is_empty() || key.len() > 200 {
                json!({ "ok": false, "op": op, "error": "key không hợp lệ" })
            } else if value_len > MAX_VALUE_BYTES {
                json!({ "ok": false, "op": op, "error": "giá trị vượt quá giới hạn 32 KB" })
            } else if let Some(root) = store_root {
                let dir = store_dir_in(root, platform, profile_id);
                let mut store = load_store(&dir);
                let mut err_msg: Option<&'static str> = None;
                if let Some(map) = store.as_object_mut() {
                    if !map.contains_key(&key) && map.len() >= MAX_STORE_KEYS {
                        err_msg = Some("đã đạt giới hạn số lượng key");
                    } else {
                        map.insert(key, value);
                    }
                }
                if let Some(msg) = err_msg {
                    json!({ "ok": false, "op": op, "error": msg })
                } else {
                    save_store(&dir, &store);
                    json!({ "ok": true, "op": op, "data": true })
                }
            } else {
                json!({ "ok": false, "op": op, "error": "không truy cập được thư mục lưu trữ" })
            }
        }
        "storage:remove" => {
            let key = parsed.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(root) = store_root {
                let dir = store_dir_in(root, platform, profile_id);
                let mut store = load_store(&dir);
                if let Some(map) = store.as_object_mut() {
                    map.remove(&key);
                }
                save_store(&dir, &store);
            }
            json!({ "ok": true, "op": op, "data": true })
        }
        "addons:list" => json!({ "ok": true, "op": op, "data": [] }),
        other => json!({ "ok": false, "op": other, "error": "op không hỗ trợ" }),
    };

    if let Some(app) = app {
        let _ = app.emit_to(
            "main",
            "bch-bridge-message",
            json!({
                "profile_id": profile_id,
                "platform": platform,
                "op": op,
                "ok": reply.get("ok").and_then(|v| v.as_bool()).unwrap_or(false),
            }),
        );
    }

    let mut reply = reply;
    if let Some(obj) = reply.as_object_mut() {
        obj.insert("id".to_string(), Value::String(id.to_string()));
    }
    Some(reply.to_string())
}

/// Xử lý một message từ trang web, trả về JSON phản hồi (hoặc None nếu không cần trả lời).
pub fn handle_message(app: &AppHandle, platform: &str, profile_id: &str, raw: &str) -> Option<String> {
    let root = app.path().app_local_data_dir().ok();
    handle_message_in(root.as_deref(), Some(app), platform, profile_id, raw)
}

/// Gắn bridge vào một cửa sổ chat. Không làm gì nếu nền tảng không phải Windows
/// hoặc WebView2 chưa sẵn sàng (khi đó trang web vẫn chạy bình thường).
pub fn attach(win: &tauri::WebviewWindow, app: AppHandle, platform: String, profile_id: String) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::WebMessageReceivedEventHandler;
        use windows::core::PWSTR;

        let platform_c = platform.clone();
        let profile_c = profile_id.clone();
        let app_c = app.clone();

        let attached = win.with_webview(move |platform_webview| unsafe {
            let core = match platform_webview.controller().CoreWebView2() {
                Ok(core) => core,
                Err(err) => {
                    eprintln!("[bridge] CoreWebView2 chưa sẵn sàng: {err}");
                    return;
                }
            };
            let core_for_reply = core.clone();

            let handler = WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut raw_ptr = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut raw_ptr).is_err() {
                    return Ok(());
                }
                if raw_ptr.is_null() {
                    return Ok(());
                }
                let raw = raw_ptr.to_string().unwrap_or_default();
                if raw.is_empty() || raw.len() > MAX_RAW_BYTES {
                    return Ok(());
                }
                if let Some(reply) = handle_message(&app_c, &platform_c, &profile_c, &raw) {
                    let wide: Vec<u16> = reply.encode_utf16().chain(std::iter::once(0)).collect();
                    let hstring = windows::core::HSTRING::from_wide(&wide[..wide.len() - 1]);
                    let _ = core_for_reply.PostWebMessageAsString(&hstring);
                }
                Ok(())
            }));

            let mut token = 0i64;
            if let Err(err) = core.add_WebMessageReceived(&handler, &mut token) {
                eprintln!("[bridge] không gắn được WebMessageReceived: {err}");
            }
        });

        if attached.is_err() {
            eprintln!("[bridge] with_webview lỗi — bridge không khả dụng cho pane này");
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (win, app, platform, profile_id);
    }
}

/// Script chèn vào đầu mỗi trang: định nghĩa `window.__BCH_BRIDGE__`.
pub fn shim_script(platform: &str, profile_id: &str) -> String {
    let plat_js = serde_json::to_string(platform).unwrap_or_else(|_| "\"\"".into());
    let pid_js = serde_json::to_string(profile_id).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"(function () {{
    if (window.__BCH_BRIDGE__) return;
    var PLAT = {plat_js};
    var PID = {pid_js};
    var seq = 0;
    var pending = {{}};
    var webview = (window.chrome && window.chrome.webview) ? window.chrome.webview : null;

    if (webview && typeof webview.addEventListener === 'function') {{
        webview.addEventListener('message', function (ev) {{
            var data = ev && ev.data;
            if (typeof data === 'string') {{
                try {{ data = JSON.parse(data); }} catch (e) {{ return; }}
            }}
            if (!data || !data.id || !pending[data.id]) return;
            var cb = pending[data.id];
            delete pending[data.id];
            try {{ cb(data); }} catch (e) {{}}
        }});
    }}

    function call(op, payload) {{
        return new Promise(function (resolve) {{
            if (!webview || typeof webview.postMessage !== 'function') {{
                resolve({{ ok: false, error: 'bridge_unavailable' }});
                return;
            }}
            seq += 1;
            var id = PID + '_' + Date.now() + '_' + seq;
            var msg = payload || {{}};
            msg.id = id;
            msg.op = op;
            pending[id] = resolve;
            try {{
                // WebView2: gửi dạng chuỗi JSON để Rust đọc bằng TryGetWebMessageAsString
                webview.postMessage(JSON.stringify(msg));
            }} catch (e) {{
                delete pending[id];
                resolve({{ ok: false, error: String(e) }});
            }}
            setTimeout(function () {{
                if (pending[id]) {{
                    delete pending[id];
                    resolve({{ ok: false, error: 'timeout' }});
                }}
            }}, 4000);
        }});
    }}

    window.addEventListener('keydown', function (e) {{
        var key = e.key || '';
        var action = '';
        if ((e.ctrlKey || e.metaKey) && !e.altKey && key === 'Tab') {{
            action = e.shiftKey ? 'prev' : 'next';
        }} else if ((e.ctrlKey || e.metaKey) && !e.altKey && key === 'PageDown') {{
            action = 'next';
        }} else if ((e.ctrlKey || e.metaKey) && !e.altKey && key === 'PageUp') {{
            action = 'prev';
        }} else if (e.altKey && !e.ctrlKey && !e.metaKey && /^Digit[1-9]$/.test(e.code || '')) {{
            action = 'open:' + e.code.slice(5);
        }}
        if (!action) return;
        e.preventDefault();
        e.stopPropagation();
        if (webview && typeof webview.postMessage === 'function') {{
            webview.postMessage(JSON.stringify({{ op: 'shortcut', action: action }}));
        }}
    }}, true);

    window.__BCH_BRIDGE__ = {{
        version: 2,
        platform: PLAT,
        profileId: PID,
        available: !!webview,
        call: call,
        ping: function () {{ return call('ping'); }},
        storageGet: function (key) {{ return call('storage:get', {{ key: key }}); }},
        storageSet: function (key, value) {{ return call('storage:set', {{ key: key, value: value }}); }},
        storageRemove: function (key) {{ return call('storage:remove', {{ key: key }}); }},
        pong: function () {{ return call('ping'); }}
    }};
}})();"#
    )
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
        let dir = std::env::temp_dir().join(format!("hcp-br-{tag}-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn bridge_storage_roundtrip_and_limits() {
        let dir = temp_dir("store");
        let set_raw = r#"{"id":"1","op":"storage:set","key":"k1","value":"v1"}"#;
        let set_res: Value =
            serde_json::from_str(&handle_message_in(Some(&dir), None, "zalo", "p1", set_raw).unwrap())
                .unwrap();
        assert_eq!(set_res["ok"], true);

        let get_raw = r#"{"id":"2","op":"storage:get","key":"k1"}"#;
        let get_res: Value =
            serde_json::from_str(&handle_message_in(Some(&dir), None, "zalo", "p1", get_raw).unwrap())
                .unwrap();
        assert_eq!(get_res["data"], "v1");

        let huge = "x".repeat(MAX_VALUE_BYTES + 10);
        let huge_raw = json!({"id":"3","op":"storage:set","key":"big","value":huge}).to_string();
        let huge_res: Value =
            serde_json::from_str(&handle_message_in(Some(&dir), None, "zalo", "p1", &huge_raw).unwrap())
                .unwrap();
        assert_eq!(huge_res["ok"], false);

        let oversized_raw = "a".repeat(MAX_RAW_BYTES + 1);
        let over_res: Value = serde_json::from_str(
            &handle_message_in(Some(&dir), None, "zalo", "p1", &oversized_raw).unwrap(),
        )
        .unwrap();
        assert_eq!(over_res["ok"], false);

        let _ = fs::remove_dir_all(&dir);
    }
}
