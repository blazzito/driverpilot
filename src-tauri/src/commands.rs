//! Lo que puede pedir la interfaz. Al añadir un comando, declararlo también
//! en `build.rs`, `capabilities/default.json` y `main.rs`.

use std::sync::{Arc, Mutex, PoisonError};

use driverpilot_core::model::{
    CatalogResult, Device, DriverOffer, Proposal, WuSearchResult, WuStatus,
};
use driverpilot_core::sources::{catalog, windows_update};
use driverpilot_core::{Error, devices, matching, wu_service};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State, WebviewWindow};

const CATALOG_PROGRESS: &str = "catalog-progress";

/// Lo que se conserva entre comandos.
pub struct AppState {
    /// Los del último escaneo: con ellos se busca y se compara.
    devices: Mutex<Arc<Vec<Device>>>,
    catalog: catalog::Client,
}

impl AppState {
    pub fn new() -> driverpilot_core::Result<Self> {
        let memory = crate::paths::local_data().map(|dir| dir.join("catalog-empty.json"));
        Ok(Self {
            devices: Mutex::default(),
            catalog: catalog::Client::new(memory)?,
        })
    }

    fn devices(&self) -> Arc<Vec<Device>> {
        Arc::clone(&self.devices.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Error para la interfaz: `code` elige el texto traducido y `detail` es el
/// mensaje técnico.
#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    detail: String,
}

impl From<Error> for CommandError {
    fn from(e: Error) -> Self {
        Self {
            code: e.code(),
            detail: e.to_string(),
        }
    }
}

/// Ejecuta en un hilo aparte algo que bloquea, para no congelar la ventana.
async fn blocking<T: Send + 'static>(
    name: &'static str,
    work: fn() -> driverpilot_core::Result<T>,
) -> Result<T, CommandError> {
    let result = match tauri::async_runtime::spawn_blocking(work).await {
        Ok(Ok(value)) => return Ok(value),
        Ok(Err(e)) => e.into(),
        Err(e) => CommandError {
            code: "internal",
            detail: e.to_string(),
        },
    };
    tracing::error!(command = name, code = result.code, "{}", result.detail);
    Err(result)
}

#[tauri::command]
pub async fn list_devices(state: State<'_, AppState>) -> Result<Vec<Device>, CommandError> {
    let devices = blocking("list_devices", devices::list_present).await?;
    *state.devices.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(devices.clone());
    Ok(devices)
}

#[tauri::command]
pub async fn get_wu_status() -> Result<WuStatus, CommandError> {
    blocking("get_wu_status", wu_service::status).await
}

#[tauri::command]
pub async fn search_windows_update() -> Result<WuSearchResult, CommandError> {
    blocking("search_windows_update", windows_update::search).await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogProgress {
    done: usize,
    total: usize,
    offer: Option<DriverOffer>,
    /// Segundos que faltan de una pausa pedida por Microsoft.
    pause_left: Option<u64>,
}

/// Puede tardar minutos: avisa con `catalog-progress` de cada dispositivo
/// consultado y de lo que encuentra.
#[tauri::command]
pub async fn search_catalog(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<CatalogResult, CommandError> {
    let progress = |p: catalog::Progress| {
        let payload = CatalogProgress {
            done: p.done,
            total: p.total,
            offer: p.offer.cloned(),
            pause_left: p.pause_left.map(|left| left.as_secs()),
        };
        let _ = window.emit(CATALOG_PROGRESS, payload);
    };
    catalog::search(&state.catalog, &state.devices(), progress)
        .await
        .map_err(|e| {
            tracing::error!("search_catalog: {e}");
            e.into()
        })
}

#[tauri::command]
pub fn compare_drivers(state: State<'_, AppState>, offers: Vec<DriverOffer>) -> Vec<Proposal> {
    matching::proposals(&state.devices(), &offers)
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
