use crate::{exit_app_gracefully, portable, WorkspaceState};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tauri_plugin_updater::UpdaterExt;

const ENDPOINT: &str =
    "https://github.com/xxquachtheanhxx/henry-chat-pro/releases/latest/download/latest.json";

#[derive(Default)]
pub struct UpdateState(AtomicBool);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress {
    version: String,
    downloaded: u64,
    total: Option<u64>,
}

struct UpdateGuard<'a>(&'a AtomicBool);

impl Drop for UpdateGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[tauri::command]
pub async fn install_available_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, UpdateState>,
    workspace: State<'_, Arc<WorkspaceState>>,
) -> Result<&'static str, String> {
    if window.label() != "main" {
        return Err("Hãy cập nhật từ cửa sổ chính".into());
    }
    let public_key = option_env!("HENRY_UPDATER_PUBLIC_KEY")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("Bản này chưa được cấu hình khóa xác thực cập nhật")?;
    if state.0.swap(true, Ordering::AcqRel) {
        return Ok("busy");
    }
    let _guard = UpdateGuard(&state.0);
    let endpoint = tauri::Url::parse(ENDPOINT).map_err(|err| err.to_string())?;
    let mut updater = app
        .updater_builder()
        .pubkey(public_key)
        .timeout(Duration::from_secs(180))
        .endpoints(vec![endpoint])
        .map_err(|err| err.to_string())?;
    let is_portable = portable::data_dir().is_some();
    if is_portable {
        let target = tauri_plugin_updater::target().ok_or("Nền tảng chưa hỗ trợ cập nhật")?;
        updater = updater.target(format!("{target}-portable"));
    }
    let update = updater.build().map_err(|err| err.to_string())?;
    let Some(update) = update.check().await.map_err(|err| err.to_string())? else {
        return Ok("current");
    };
    let mut downloaded = 0;
    let mut last_emit = std::time::Instant::now();
    let progress = |chunk: usize, total: Option<u64>| {
        downloaded += chunk as u64;
        if chunk == 0 || last_emit.elapsed() >= Duration::from_millis(250) {
            let _ = window.emit(
                "bch-update-progress",
                DownloadProgress {
                    version: update.version.clone(),
                    downloaded,
                    total,
                },
            );
            last_emit = std::time::Instant::now();
        }
    };
    let mut progress = progress;
    progress(0, None);
    let bytes = update
        .download(progress, || {})
        .await
        .map_err(|err| err.to_string())?;
    if is_portable {
        #[cfg(windows)]
        {
            portable::stage(&bytes).map_err(|err| err.to_string())?;
            exit_app_gracefully(&app, workspace.inner());
        }
        #[cfg(not(windows))]
        return Err("Cập nhật portable chỉ hỗ trợ Windows".into());
    } else {
        update.install(bytes).map_err(|err| err.to_string())?;
    }
    Ok("installing")
}
