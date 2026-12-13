// Sin consola junto a la ventana en la versión final.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod commands;
mod logs;
mod paths;
mod updater;

use driverpilot_core::{safety, wu_service};
use tauri::{Emitter, Manager};

const WINDOW_MAXIMIZED: &str = "window-maximized";
const CLOSE_BLOCKED: &str = "close-blocked";

fn main() {
    // Debe vivir hasta el final: al soltarse, vacía los logs pendientes.
    let _logs = logs::init();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "inicio");

    // Antes que Tauri, que ya usa COM.
    if let Err(e) = driverpilot_core::com::allow_system_services() {
        tracing::error!("seguridad de COM: {e}");
    }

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
        .setup(|_| {
            // Aquí ya se sabe que no hay otra copia abierta. En un hilo, para no
            // retrasar la ventana: solo actúa tras un cierre inesperado.
            std::thread::spawn(|| {
                safety::restore::recover();
                wu_service::recover();
                safety::update::clean();
            });
            Ok(())
        })
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::Pending::default())
        .manage(commands::AppState::new()?)
        .invoke_handler(tauri::generate_handler![
            commands::list_devices,
            commands::get_wu_status,
            commands::search_windows_update,
            commands::search_catalog,
            commands::compare_drivers,
            commands::get_restore_status,
            commands::create_restore_point,
            commands::open_system_protection,
            commands::estimate_backup,
            commands::create_backup,
            commands::list_backups,
            commands::delete_backup,
            commands::install_drivers,
            commands::cancel_install,
            commands::skip_install,
            commands::list_history,
            commands::revert_update,
            commands::restart_windows,
            updater::check_app_update,
            updater::install_app_update,
            commands::get_exclusions,
            commands::set_exclusions,
            commands::set_theme,
            commands::window_ready,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_is_maximized,
            commands::window_start_drag,
            commands::window_close,
        ])
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Resized(_) => {
                // Para el botón maximizar/restaurar de la barra propia.
                let maximized = window.is_maximized().unwrap_or(false);
                let _ = window.emit(WINDOW_MAXIMIZED, maximized);
            }
            // Un cambio del sistema no se corta a mitad.
            tauri::WindowEvent::CloseRequested { api, .. } if safety::in_progress() => {
                api.prevent_close();
                let _ = window.emit(CLOSE_BLOCKED, ());
            }
            _ => {}
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
