// Sin consola junto a la ventana en la versión final.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod commands;
mod logs;
mod paths;

use tauri::{Emitter, Manager};

const WINDOW_MAXIMIZED: &str = "window-maximized";

fn main() {
    // Debe vivir hasta el final: al soltarse, vacía los logs pendientes.
    let _logs = logs::init();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "inicio");

    if let Err(e) = run() {
        tracing::error!("la app no pudo arrancar: {e}");
        eprintln!("La app no pudo arrancar: {e}");
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .manage(commands::AppState::new()?)
        .invoke_handler(tauri::generate_handler![
            commands::list_devices,
            commands::get_wu_status,
            commands::search_windows_update,
            commands::search_catalog,
            commands::compare_drivers,
            commands::set_theme,
            commands::window_ready,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_is_maximized,
            commands::window_start_drag,
            commands::window_close,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                // Para el botón maximizar/restaurar de la barra propia.
                let maximized = window.is_maximized().unwrap_or(false);
                let _ = window.emit(WINDOW_MAXIMIZED, maximized);
            }
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
