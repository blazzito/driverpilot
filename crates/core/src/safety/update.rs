//! Ejecuta el instalador de una versión nueva de la app.

use std::path::Path;

use super::{begin, is_elevated, store};
use crate::error::{Error, Result};

const FOLDER: &str = "update";

/// Guarda el instalador, ya verificado, y lo abre. Después hay que cerrar la
/// app; el instalador la vuelve a abrir.
///
/// Va en la carpeta protegida y no en la temporal: se ejecuta como
/// administrador, y allí cualquier programa podría cambiarlo antes.
pub fn run_installer(contents: &[u8]) -> Result<()> {
    let turn = begin()?;
    let dir = turn.root.join(FOLDER);
    remove(&dir);
    let file = dir.join("instalador.exe");
    store::write_atomic(&file, contents).map_err(|e| Error::io("guardar la actualización", e))?;
    // Instalación con solo una barra de progreso, sobre la versión anterior, y
    // abrir la app al terminar.
    std::process::Command::new(&file)
        .args(["/P", "/R", "/UPDATE"])
        .spawn()
        .map(drop)
        .map_err(|e| Error::io("abrir el instalador", e))
}

/// Borra el instalador de la última actualización. Llamar al arrancar.
pub fn clean() {
    if is_elevated()
        && let Ok(Some(root)) = store::existing()
    {
        remove(&root.join(FOLDER));
    }
}

/// Si el instalador sigue abierto no se puede: se borrará la próxima vez.
fn remove(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!("no se pudo borrar {}: {e}", dir.display());
        }
        _ => {}
    }
}
