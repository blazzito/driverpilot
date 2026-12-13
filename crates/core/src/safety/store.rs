//! `%ProgramData%\DriverPilot`: respaldos y datos con los que la app, que es
//! administradora, cambia el sistema. Solo los administradores pueden escribir.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
};
use windows::Win32::Storage::FileSystem::{
    CreateDirectoryW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, READ_CONTROL,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_ProgramData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::{HSTRING, PWSTR};

use crate::error::{Error, Result};

/// Propietario: administradores. Control total para SYSTEM y administradores,
/// lectura para usuarios, sin heredar nada de `ProgramData`, donde cualquiera
/// puede crear archivos.
///
/// El final es la etiqueta de integridad alta, que un programa sin elevar no
/// puede poner. Sin ella no bastaría: podría traer aquí una carpeta creada por
/// un administrador en otro sitio, con contenido suyo, y copiar lo demás.
const ACCESS: &str =
    "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)S:(ML;OICI;NW;;;HI)";

/// Memoria que Windows pide liberar con `LocalFree`.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: lo reservó Windows para quien llama y solo se libera aquí.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// No se usa la variable `%ProgramData%`: un usuario puede cambiarla.
fn path() -> Result<PathBuf> {
    // SAFETY: la cadena devuelta se copia y después se libera una vez.
    let base = unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT, None)
            .map_err(Error::Windows)?;
        let base = String::from_utf16_lossy(raw.as_wide());
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        base
    };
    Ok(PathBuf::from(base).join("DriverPilot"))
}

/// La carpeta si ya existe y es de confianza.
pub fn existing() -> Result<Option<PathBuf>> {
    let path = path()?;
    match open(&path) {
        Ok(folder) if is_trusted(&folder)? => Ok(Some(path)),
        Ok(_) => Err(Error::UnsafeFolder(path.display().to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io("leer la carpeta de respaldos", e)),
    }
}

/// La carpeta, creándola si hace falta. Necesita administrador.
pub fn ensure() -> Result<PathBuf> {
    if let Some(path) = existing()? {
        return Ok(path);
    }
    let path = path()?;
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `descriptor` queda en manos de `Descriptor` y vive hasta después
    // de crear la carpeta.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(ACCESS),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
        .map_err(Error::Windows)?;
        let _descriptor = Descriptor(descriptor);
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        // Nace ya protegida: no hay un instante en que otro pueda escribir.
        CreateDirectoryW(&HSTRING::from(path.as_path()), Some(&attributes))
            .map_err(Error::Windows)?;
    }
    // Y se comprueba como las demás veces.
    existing()?.ok_or_else(|| Error::UnsafeFolder(path.display().to_string()))
}

/// Abre la carpeta en sí: si es un enlace, el enlace, y no su destino. Todo se
/// comprueba sobre lo abierto, para que nadie lo cambie a mitad.
fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0 | READ_CONTROL.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
}

fn is_trusted(folder: &File) -> Result<bool> {
    let attributes = folder
        .metadata()
        .map_err(|e| Error::io("leer la carpeta de respaldos", e))?
        .file_attributes();
    Ok(attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0
        && attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
        && is_expected_access(&access(folder)?))
}

/// Propietario, permisos y etiqueta de integridad, como texto SDDL.
fn access(folder: &File) -> Result<String> {
    let parts = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION;
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let mut text = PWSTR::null();
    // SAFETY: el identificador es válido mientras viva `folder`; las dos
    // reservas de Windows se liberan una vez, después de copiar el texto.
    unsafe {
        let status = GetSecurityInfo(
            HANDLE(folder.as_raw_handle()),
            SE_FILE_OBJECT,
            parts,
            None,
            None,
            None,
            None,
            Some(&mut descriptor),
        );
        if status != ERROR_SUCCESS {
            return Err(Error::Windows(status.to_hresult().into()));
        }
        let _descriptor = Descriptor(descriptor);
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            parts,
            &mut text,
            None,
        )
        .map_err(Error::Windows)?;
        let copy = String::from_utf16_lossy(text.as_wide());
        LocalFree(Some(HLOCAL(text.as_ptr().cast())));
        Ok(copy)
    }
}

/// Tiene que ser exactamente la que crea la app. `AI` solo indica que Windows
/// ya repartió los permisos a lo que hay dentro.
fn is_expected_access(sddl: &str) -> bool {
    sddl.replace("D:PAI(", "D:P(").replace("S:AI(", "S:(") == ACCESS
}

/// Escribe el archivo entero o nada: un corte no deja uno a medias.
pub fn write_atomic(file: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = file.with_extension("tmp");
    let mut out = File::create(&temporary)?;
    out.write_all(contents)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&temporary, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_carpetas_que_no_creo_la_app() {
        let dir = std::env::temp_dir().join(format!("driverpilot-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let own = is_trusted(&open(&dir).unwrap()).unwrap();
        std::fs::remove_dir(&dir).unwrap();
        assert!(!own);
        // De SYSTEM, pero no es la nuestra.
        assert!(!is_trusted(&open(Path::new(r"C:\Users")).unwrap()).unwrap());
    }

    #[test]
    fn exige_los_permisos_exactos() {
        assert!(is_expected_access(ACCESS));
        assert!(is_expected_access(&ACCESS.replace("D:P(", "D:PAI(")));
        // Con herencia, sin etiqueta, con otro propietario o con más permisos.
        assert!(!is_expected_access(&ACCESS.replace("D:P(", "D:AI(")));
        assert!(!is_expected_access(
            &ACCESS.replace("S:(ML;OICI;NW;;;HI)", "")
        ));
        assert!(!is_expected_access(&ACCESS.replace("O:BA", "O:SY")));
        assert!(!is_expected_access(&ACCESS.replace("0x1200a9", "FA")));
    }
}
