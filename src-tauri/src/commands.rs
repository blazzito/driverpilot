//! Lo que puede pedir la interfaz. Al añadir un comando, declararlo también
//! en `build.rs`, `capabilities/default.json` y `main.rs`.

use driverpilot_core::model::{Device, WuSearchResult, WuStatus};
use driverpilot_core::sources::windows_update;
use driverpilot_core::{devices, wu_service};
use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;

/// Error para la interfaz: `code` elige el texto traducido y `detail` es el
/// mensaje técnico.
#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    detail: String,
}

/// Ejecuta en un hilo aparte algo que bloquea, para no congelar la ventana.
async fn blocking<T: Send + 'static>(
    name: &'static str,
    work: fn() -> driverpilot_core::Result<T>,
) -> Result<T, CommandError> {
    let result = match tauri::async_runtime::spawn_blocking(work).await {
        Ok(Ok(value)) => return Ok(value),
        Ok(Err(e)) => CommandError {
            code: e.code(),
            detail: e.to_string(),
        },
        Err(e) => CommandError {
            code: "internal",
            detail: e.to_string(),
        },
    };
    tracing::error!(command = name, code = result.code, "{}", result.detail);
    Err(result)
}

#[tauri::command]
pub async fn list_devices() -> Result<Vec<Device>, CommandError> {
    blocking("list_devices", devices::list_present).await
}

#[tauri::command]
pub async fn get_wu_status() -> Result<WuStatus, CommandError> {
    blocking("get_wu_status", wu_service::status).await
}

#[tauri::command]
pub async fn search_windows_update() -> Result<WuSearchResult, CommandError> {
    blocking("search_windows_update", windows_update::search).await
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// Tema de la ventana, para que Mica combine con la interfaz.
#[tauri::command]
pub fn set_theme(window: WebviewWindow, theme: Theme) {
    let theme = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    let _ = window.set_theme(theme);
}

/// La interfaz ya pintó: mostrar la ventana, sin destello en blanco.
#[tauri::command]
pub fn window_ready(window: WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
pub fn window_is_maximized(window: WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
pub fn window_start_drag(window: WebviewWindow) {
    let _ = window.start_dragging();
}

#[tauri::command]
pub fn window_close(window: WebviewWindow) {
    let _ = window.close();
}
