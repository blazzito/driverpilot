//! Carpetas de la app.

use std::path::PathBuf;

/// `%LOCALAPPDATA%\DriverPilot`: logs y datos que se pueden perder. Cualquier
/// programa del usuario puede escribir aquí, así que nada de lo que se guarde
/// debe bastar para instalar algo. Los respaldos van en `%ProgramData%`.
pub fn local_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("DriverPilot"))
}
