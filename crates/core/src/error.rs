use thiserror::Error;
use windows::core::HRESULT;

#[derive(Debug, Error)]
pub enum Error {
    #[error("No se pudo leer la lista de dispositivos de Windows: {0}")]
    EnumerateDevices(#[source] windows::core::Error),
    #[error("No se pudo leer el estado de Windows Update: {0}")]
    WuStatus(#[source] windows::core::Error),
    #[error("Windows Update está deshabilitado")]
    WuDisabled,
    #[error("Windows Update no pudo completar la búsqueda: {0}")]
    WuSearch(#[source] windows::core::Error),
    #[error("Windows Update terminó la búsqueda con el resultado {0}")]
    WuSearchResult(i32),
    #[error("La búsqueda en Windows Update se interrumpió")]
    WuThread,
    #[error("No se pudo leer la versión de Windows")]
    WindowsBuild,
    #[error("No se pudo conectar con el Catalog de Microsoft: {0}")]
    CatalogNetwork(String),
    #[error("El Catalog de Microsoft recibió demasiadas búsquedas y pide esperar")]
    CatalogBusy,
    #[error("El Catalog de Microsoft devolvió una página que no se reconoce")]
    CatalogFormat,
    #[error("Hace falta ejecutar la app como administrador")]
    NeedsAdmin,
    #[error("Ya hay otra operación en curso")]
    Busy,
    #[error("Protección del sistema está desactivada")]
    ProtectionOff,
    #[error("Windows no pudo crear el punto de restauración (código {0})")]
    RestorePoint(u32),
    #[error("Windows no guardó el punto de restauración")]
    RestorePointMissing,
    #[error("No se pudieron leer los puntos de restauración: {0}")]
    RestoreList(#[source] windows::core::Error),
    #[error("La lectura de los puntos de restauración se interrumpió")]
    RestoreThread,
    #[error("Ningún dispositivo usa un driver de fabricante que respaldar")]
    NothingToBackUp,
    #[error("pnputil terminó con el código {0}")]
    Pnputil(i32),
    #[error("El driver exportado está incompleto")]
    IncompleteBackup,
    #[error("Ese respaldo ya no existe")]
    UnknownBackup,
    #[error("La carpeta {0} no la creó la app, o alguien cambió sus permisos")]
    UnsafeFolder(String),
    #[error("No se pudo {action}: {source}")]
    Io {
        action: &'static str,
        source: std::io::Error,
    },
    #[error("Windows devolvió un error: {0}")]
    Windows(#[source] windows::core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn io(action: &'static str, source: std::io::Error) -> Self {
        Self::Io { action, source }
    }

    /// Identificador estable con el que la interfaz elige el mensaje.
    pub fn code(&self) -> &'static str {
        match self {
            Self::EnumerateDevices(_) => "devices",
            Self::WuStatus(_) => "wuStatus",
            Self::WuDisabled => "wuDisabled",
            Self::WuSearch(e) if is_offline(e.code()) => "offline",
            Self::WuSearch(e) if e.code() == SERVICE_DISABLED => "wuDisabled",
            Self::WuSearch(_) | Self::WuSearchResult(_) | Self::WuThread => "wuSearch",
            Self::WindowsBuild | Self::Windows(_) => "internal",
            Self::CatalogNetwork(_) => "catalogNetwork",
            Self::CatalogBusy => "catalogBusy",
            Self::CatalogFormat => "catalogFormat",
            Self::NeedsAdmin => "needsAdmin",
            Self::Busy => "busy",
            Self::ProtectionOff => "protectionOff",
            Self::RestorePoint(_)
            | Self::RestorePointMissing
            | Self::RestoreList(_)
            | Self::RestoreThread => "restorePoint",
            Self::NothingToBackUp => "nothingToBackUp",
            Self::Pnputil(_) | Self::IncompleteBackup => "backup",
            Self::UnknownBackup => "unknownBackup",
            Self::UnsafeFolder(_) => "unsafeFolder",
            Self::Io { .. } => "io",
        }
    }
}

const fn hresult(code: u32) -> HRESULT {
    HRESULT(code.cast_signed())
}

/// HRESULT de ERROR_SERVICE_DISABLED.
const SERVICE_DISABLED: HRESULT = hresult(0x8007_0422);

/// Errores de red de WinHTTP, tal cual o envueltos por Windows Update.
fn is_offline(code: HRESULT) -> bool {
    const CODES: [HRESULT; 6] = [
        hresult(0x8007_2EE2), // tiempo agotado
        hresult(0x8007_2EE7), // nombre no resuelto
        hresult(0x8007_2EFD), // no se pudo conectar
        hresult(0x8007_2EFE), // conexión cortada
        hresult(0x8024_402C), // WU_E_PT_WINHTTP_NAME_NOT_RESOLVED
        hresult(0x8024_001F), // WU_E_NO_CONNECTION
    ];
    CODES.contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distingue_sin_red_y_servicio_deshabilitado() {
        let code = |c| Error::WuSearch(windows::core::Error::from_hresult(hresult(c))).code();
        assert_eq!(code(0x8024_402C), "offline");
        assert_eq!(code(0x8007_0422), "wuDisabled");
        assert_eq!(code(0x8024_0022), "wuSearch");
    }
}
