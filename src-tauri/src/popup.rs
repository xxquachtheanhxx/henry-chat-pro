use crate::{portable, reveal_main_window, WorkspaceState};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

const LABEL: &str = "message-popup";
const CHANGED: &str = "bch-message-popup-changed";
const WIDTH: f64 = 350.0;
const HEIGHT: f64 = 130.0;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    profile_id: String,
    profile_name: String,
    platform: String,
    title: String,
    body: String,
    theme: String,
}

#[derive(Clone, Serialize)]
pub struct Popup {
    id: u32,
    message: Message,
}

#[derive(Default)]
pub struct PopupState(Mutex<PopupInner>);

#[derive(Default)]
struct PopupInner {
    enabled: bool,
    sequence: u32,
    current: Option<Popup>,
}

#[tauri::command]
pub async fn set_message_popups(
    window: WebviewWindow,
    state: State<'_, PopupState>,
    enabled: bool,
) -> Result<(), String> {
    require_window(&window, "main")?;
    let mut inner = state.0.lock().map_err(|err| err.to_string())?;
    inner.enabled = enabled;
    if !enabled {
        inner.current = None;
        if let Some(popup) = window.app_handle().get_webview_window(LABEL) {
            popup.hide().map_err(|err| err.to_string())?;
            let _ = popup.emit(CHANGED, ());
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn show_message_popup(
    window: WebviewWindow,
    state: State<'_, PopupState>,
    mut message: Message,
) -> Result<(), String> {
    require_window(&window, "main")?;
    message.title = message.title.chars().take(180).collect();
    message.body = message.body.chars().take(320).collect();
    message.profile_name = message.profile_name.chars().take(120).collect();

    let mut inner = state.0.lock().map_err(|err| err.to_string())?;
    if !inner.enabled {
        return Ok(());
    }
    let app = window.app_handle();
    let popup = match app.get_webview_window(LABEL) {
        Some(popup) => popup,
        None => {
            let mut builder =
                WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
                    .title("Tin nhắn mới")
                    .inner_size(WIDTH, HEIGHT)
                    .always_on_top(true)
                    .decorations(false)
                    .skip_taskbar(true)
                    .resizable(false)
                    .focused(false)
                    .focusable(false)
                    .visible(false);
            if let Some(data) = portable::data_dir() {
                builder = builder.data_directory(data.join("popup_webview"));
            }
            builder.build().map_err(|err| err.to_string())?
        }
    };
    inner.sequence = inner.sequence.wrapping_add(1);
    inner.current = Some(Popup {
        id: inner.sequence,
        message,
    });
    popup.emit(CHANGED, ()).map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn get_message_popup(
    window: WebviewWindow,
    state: State<'_, PopupState>,
) -> Result<Option<Popup>, String> {
    require_window(&window, LABEL)?;
    Ok(state
        .0
        .lock()
        .map_err(|err| err.to_string())?
        .current
        .clone())
}

#[tauri::command]
pub async fn reveal_message_popup(
    window: WebviewWindow,
    state: State<'_, PopupState>,
    id: u32,
) -> Result<(), String> {
    require_window(&window, LABEL)?;
    let inner = state.0.lock().map_err(|err| err.to_string())?;
    if inner.current.as_ref().is_none_or(|popup| popup.id != id) {
        return Ok(());
    }
    let main = window
        .app_handle()
        .get_webview_window("main")
        .ok_or("Cửa sổ chính chưa sẵn sàng")?;
    let monitor = main
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .ok_or("Không tìm thấy màn hình để hiện popup")?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let margin = (12.0 * scale).round() as i32;
    let width = ((WIDTH * scale).round() as u32).min(area.size.width);
    let height = ((HEIGHT * scale).round() as u32).min(area.size.height);
    let x = area.position.x + (area.size.width as i32 - width as i32 - margin).max(0);
    let y = area.position.y + (area.size.height as i32 - height as i32 - margin).max(0);
    window
        .set_size(PhysicalSize::new(width, height))
        .map_err(|err| err.to_string())?;
    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|err| err.to_string())?;
    window.show().map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn dismiss_message_popup(
    window: WebviewWindow,
    state: State<'_, PopupState>,
    id: u32,
) -> Result<(), String> {
    take_popup(&window, &state, id)?;
    Ok(())
}

#[tauri::command]
pub async fn open_popup_profile(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, PopupState>,
    workspace: State<'_, Arc<WorkspaceState>>,
    id: u32,
) -> Result<(), String> {
    if let Some(popup) = take_popup(&window, &state, id)? {
        app.emit_to("main", "bch-tray-select-profile", popup.message.profile_id)
            .map_err(|err| err.to_string())?;
        reveal_main_window(&app, workspace.inner());
    }
    Ok(())
}

fn take_popup(
    window: &WebviewWindow,
    state: &PopupState,
    id: u32,
) -> Result<Option<Popup>, String> {
    require_window(window, LABEL)?;
    let mut inner = state.0.lock().map_err(|err| err.to_string())?;
    if inner.current.as_ref().is_none_or(|popup| popup.id != id) {
        return Ok(None);
    }
    window.hide().map_err(|err| err.to_string())?;
    let popup = inner.current.take();
    let _ = window.emit(CHANGED, ());
    Ok(popup)
}

fn require_window(window: &WebviewWindow, label: &str) -> Result<(), String> {
    if window.label() == label {
        Ok(())
    } else {
        Err("Cửa sổ không có quyền thực hiện thao tác này".to_string())
    }
}
