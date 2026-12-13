//! Lo que puede pedir la interfaz. Al añadir un comando, declararlo también
//! en `build.rs`, `capabilities/default.json` y `main.rs`.

use driverpilot_core::{devices, model::Device};
use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;

/// Error para la interfaz: `code` elige el texto traducido y `detail` es el
/// mensaje técnico.
#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    detail: String,
}

#[tauri::command]
pub async fn list_devices() -> Result<Vec<Device>, CommandError> {
    let result = tauri::async_runtime::spawn_blocking(devices::list_present)
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r.map_err(|e| e.to_string()));
    result.map_err(|detail| {
        tracing::error!("list_devices: {detail}");
        CommandError {
            code: "devices",
            detail,
        }
    })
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
