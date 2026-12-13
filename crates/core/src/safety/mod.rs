//! Lo que protege el sistema antes de cambiar un driver: punto de restauración,
//! respaldo de los drivers instalados y exclusiones.

pub mod backup;
pub mod exclusions;
pub mod restore;
pub(crate) mod store;
pub(crate) mod system;
pub mod update;

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::ERROR_SHARING_VIOLATION;

pub use system::{is_elevated, open_system_protection, restart};

use crate::error::{Error, Result};

static IN_PROGRESS: AtomicBool = AtomicBool::new(false);

/// Si esta app está cambiando el sistema ahora: no se debe cerrar.
pub fn in_progress() -> bool {
    IN_PROGRESS.load(Ordering::SeqCst)
}

/// Turno para cambiar el sistema, uno a la vez en todo el PC.
pub(crate) struct Turn {
    /// La carpeta protegida.
    pub(crate) root: PathBuf,
    /// Abierto sin compartir: Windows rechaza a cualquier otro, también de otro
    /// usuario, y lo suelta solo si la app se cierra de golpe.
    _lock: File,
}

impl Drop for Turn {
    fn drop(&mut self) {
        IN_PROGRESS.store(false, Ordering::SeqCst);
    }
}

/// Comprueba los permisos y reserva el turno hasta que se suelta.
pub(crate) fn begin() -> Result<Turn> {
    if !is_elevated() {
        return Err(Error::NeedsAdmin);
    }
    let root = store::ensure()?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join("lock"))
        .map_err(|e| {
            if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0.cast_signed()) {
                Error::Busy
            } else {
                Error::io("reservar el turno", e)
            }
        })?;
    IN_PROGRESS.store(true, Ordering::SeqCst);
    Ok(Turn { root, _lock: lock })
}
