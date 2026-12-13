//! Dispositivos PnP presentes y el driver que usa cada uno.

mod classify;
pub(crate) mod decode;
mod win32;

use crate::error::Result;
use crate::model::Device;

/// Enumera los dispositivos presentes, ordenados por nombre. Solo lee: no
/// necesita permisos de administrador. Bloquea unos instantes; desde código
/// asíncrono, llamar en un hilo aparte.
pub fn list_present() -> Result<Vec<Device>> {
    let mut devices = win32::enumerate()?;
    devices.sort_by_cached_key(|d| (d.name.to_lowercase(), d.instance_id.clone()));
    tracing::info!(total = devices.len(), "dispositivos enumerados");
    Ok(devices)
}
