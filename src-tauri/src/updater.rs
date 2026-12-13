//! Versiones nuevas de la app, publicadas en GitHub: lo único que no se
//! consulta a Microsoft. Nada se descarga sin que el usuario lo acepte.
//!
//! El plugin lee `latest.json` de la última versión (`plugins.updater` en
//! tauri.conf.json) y verifica la firma del instalador con la clave pública
//! que va en la app. La interfaz no tiene permisos del plugin: usa los
//! comandos de aquí.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use driverpilot_core::safety;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::commands::CommandError;

const UPDATE_PROGRESS: &str = "app-update-progress";
/// Sin respuesta en este tiempo, la búsqueda falla.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// La versión encontrada, a la espera de que el usuario la acepte.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

impl Pending {
    fn lock(&self) -> MutexGuard<'_, Option<Update>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Serialize)]
pub struct Available {
    version: String,
    /// En español y en inglés, separadas por una línea `---`.
    notes: Option<String>,
}

/// `None` si ya se tiene la última.
#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    pending: State<'_, Pending>,
) -> Result<Option<Available>, CommandError> {
    let found = async {
        let updater = app.updater_builder().timeout(CHECK_TIMEOUT).build()?;
        updater.check().await
    }
    .await
    .map_err(|e| CommandError::new("updateCheck", &e))?;
    let available = found.as_ref().map(|update| Available {
        version: update.version.clone(),
        notes: update.body.clone(),
    });
    *pending.lock() = found;
    Ok(available)
}

/// Descarga, verifica la firma, abre el instalador y cierra la app. Avisa del
/// porcentaje con `app-update-progress`; `null` si no se conoce el tamaño.
#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    pending: State<'_, Pending>,
) -> Result<(), CommandError> {
    let mut update = pending
        .lock()
        .clone()
        .ok_or_else(|| CommandError::new("updateInstall", &"no hay ninguna pendiente"))?;
    // No hereda el límite de la búsqueda.
    update.timeout = Some(DOWNLOAD_TIMEOUT);

    let mut received = 0;
    let mut last = None;
    let contents = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                let percent = total
                    .filter(|total| *total > 0)
                    .map(|total| (received * 100 / total).min(100));
                if last != Some(percent) {
                    last = Some(percent);
                    let _ = app.emit(UPDATE_PROGRESS, percent);
                }
            },
            || {},
        )
        .await
        .map_err(|e| CommandError::new("updateInstall", &e))?;
    tracing::info!(
        version = update.version,
        "actualización de la app verificada"
    );
    // Falla si se están cambiando drivers: cerrar la app los dejaría a medias.
    crate::commands::blocking("install_app_update", move || {
        safety::update::run_installer(&contents)
    })
    .await?;
    app.exit(0);
    Ok(())
}
