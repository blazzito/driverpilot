//! Lo que puede pedir la interfaz. Al añadir un comando, declararlo también
//! en `build.rs`, `capabilities/default.json` y `main.rs`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use driverpilot_core::installer::{history, revert, watch};
use driverpilot_core::model::{
    CatalogResult, Device, DriverOffer, Proposal, WuSearchResult, WuStatus,
};
use driverpilot_core::safety;
use driverpilot_core::safety::backup::{self, Backup, Estimate};
use driverpilot_core::safety::exclusions::{self, Exclusions};
use driverpilot_core::safety::restore::{self, RestorePoint, RestoreStatus};
use driverpilot_core::sources::{catalog, windows_update};
use driverpilot_core::{Error, devices, installer, matching, wu_service};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State, WebviewWindow};

const CATALOG_PROGRESS: &str = "catalog-progress";
const BACKUP_PROGRESS: &str = "backup-progress";
const INSTALL_PROGRESS: &str = "install-progress";

/// Lo que se conserva entre comandos.
pub struct AppState {
    /// Los del último escaneo: con ellos se busca y se compara.
    devices: Mutex<Arc<Vec<Device>>>,
    catalog: catalog::Client,
    exclusions: Mutex<Exclusions>,
    /// Lo que se pidió cancelar o saltar de la actualización en curso.
    stop_install: watch::Sender<installer::Stop>,
}

impl AppState {
    pub fn new() -> driverpilot_core::Result<Self> {
        let memory = crate::paths::local_data().map(|dir| dir.join("catalog-empty.json"));
        Ok(Self {
            devices: Mutex::default(),
            catalog: catalog::Client::new(memory)?,
            exclusions: Mutex::new(load_exclusions()),
            stop_install: watch::Sender::default(),
        })
    }

    fn devices(&self) -> Arc<Vec<Device>> {
        Arc::clone(&self.devices.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn exclusions(&self) -> MutexGuard<'_, Exclusions> {
        self.exclusions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn exclusions_file() -> driverpilot_core::Result<PathBuf> {
    exclusions::file(&crate::paths::local_data().unwrap_or_default())
}

/// Si no se pueden leer, se usan las iniciales, que son prudentes. Un archivo
/// dañado se aparta: guardar encima borraría lo que el usuario eligió.
fn load_exclusions() -> Exclusions {
    let result = exclusions_file().and_then(|file| {
        Exclusions::load(&file).inspect_err(|_| {
            let _ = std::fs::rename(&file, file.with_extension("dañado.json"));
        })
    });
    result.unwrap_or_else(|e| {
        tracing::error!("{e}");
        Exclusions::default()
    })
}

/// Error para la interfaz: `code` elige el texto traducido y `detail` es el
/// mensaje técnico.
#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    detail: String,
}

impl CommandError {
    pub fn new(code: &'static str, detail: &dyn std::fmt::Display) -> Self {
        tracing::error!(code, "{detail}");
        Self {
            code,
            detail: detail.to_string(),
        }
    }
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
pub async fn blocking<T: Send + 'static>(
    name: &'static str,
    work: impl FnOnce() -> driverpilot_core::Result<T> + Send + 'static,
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

/// `enable_service`: el usuario aceptó activar Windows Update mientras busca.
#[tauri::command]
pub async fn search_windows_update(enable_service: bool) -> Result<WuSearchResult, CommandError> {
    blocking("search_windows_update", move || {
        windows_update::search(enable_service)
    })
    .await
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
    matching::proposals(&state.devices(), &offers, &state.exclusions())
}

/// Instala solo lo que se le pasa, después de comprobarlo todo de nuevo. Avisa
/// con `install-progress`.
#[tauri::command]
pub async fn install_drivers(
    window: WebviewWindow,
    state: State<'_, AppState>,
    items: Vec<installer::Item>,
    options: installer::Options,
) -> Result<installer::Report, CommandError> {
    let exclusions = state.exclusions().clone();
    let progress = move |p| {
        let _ = window.emit(INSTALL_PROGRESS, p);
    };
    state.stop_install.send_replace(installer::Stop::default());
    let stop = state.stop_install.subscribe();
    installer::run(&state.catalog, items, options, exclusions, stop, progress)
        .await
        .map_err(|e| {
            tracing::error!("install_drivers: {e}");
            e.into()
        })
}

/// Solo tiene efecto mientras se descarga y se comprueba.
#[tauri::command]
pub fn cancel_install(state: State<'_, AppState>) {
    state.stop_install.send_modify(|stop| stop.all = true);
}

/// Salta una y sigue con las demás. Igual que cancelar: solo antes de instalar.
#[tauri::command]
pub fn skip_install(state: State<'_, AppState>, update_id: String) {
    state.stop_install.send_modify(|stop| {
        stop.skip.insert(update_id);
    });
}

#[tauri::command]
pub async fn list_history() -> Result<Vec<history::Entry>, CommandError> {
    blocking("list_history", history::list).await
}

/// Deshace una actualización del historial. Avisa con `install-progress`.
#[tauri::command]
pub async fn revert_update(
    window: WebviewWindow,
    key: history::Key,
    options: revert::Options,
) -> Result<revert::Reverted, CommandError> {
    blocking("revert_update", move || {
        revert::run(&key, &options, |p| {
            let _ = window.emit(INSTALL_PROGRESS, p);
        })
    })
    .await
}

#[tauri::command]
pub async fn restart_windows() -> Result<(), CommandError> {
    blocking("restart_windows", safety::restart).await
}

#[tauri::command]
pub fn get_exclusions(state: State<'_, AppState>) -> Exclusions {
    state.exclusions().clone()
}

/// Solo se aplican si se pudieron guardar.
#[tauri::command]
pub fn set_exclusions(
    state: State<'_, AppState>,
    exclusions: Exclusions,
) -> Result<(), CommandError> {
    let mut current = state.exclusions();
    exclusions_file()
        .and_then(|file| exclusions.save(&file))
        .inspect_err(|e| tracing::error!("{e}"))?;
    *current = exclusions;
    Ok(())
}

#[tauri::command]
pub async fn get_restore_status() -> Result<RestoreStatus, CommandError> {
    blocking("get_restore_status", || Ok(restore::status())).await
}

#[tauri::command]
pub async fn create_restore_point(description: String) -> Result<RestorePoint, CommandError> {
    blocking("create_restore_point", move || {
        restore::create(&description)
    })
    .await
}

#[tauri::command]
pub async fn open_system_protection() -> Result<(), CommandError> {
    blocking("open_system_protection", safety::open_system_protection).await
}

#[tauri::command]
pub async fn estimate_backup() -> Result<Estimate, CommandError> {
    blocking("estimate_backup", || {
        Ok(backup::estimate(&devices::list_present()?))
    })
    .await
}

#[derive(Clone, Serialize)]
struct BackupProgress {
    done: usize,
    total: usize,
}

/// Respalda todos los drivers de fabricante en uso. Avisa con `backup-progress`.
#[tauri::command]
pub async fn create_backup(window: WebviewWindow) -> Result<Backup, CommandError> {
    blocking("create_backup", move || {
        // Se leen de nuevo: pudieron cambiar desde el último escaneo.
        backup::create(&devices::list_present()?, |done, total| {
            let _ = window.emit(BACKUP_PROGRESS, BackupProgress { done, total });
        })
    })
    .await
}

#[tauri::command]
pub async fn list_backups() -> Result<Vec<Backup>, CommandError> {
    blocking("list_backups", backup::list).await
}

#[tauri::command]
pub async fn delete_backup(id: String) -> Result<(), CommandError> {
    blocking("delete_backup", move || backup::delete(&id)).await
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
