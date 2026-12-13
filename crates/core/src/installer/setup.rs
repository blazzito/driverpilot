//! Firmas, compatibilidad e instalación de un paquete. Todo el `unsafe` de la
//! instalación desde el Catalog vive aquí.

use std::collections::HashSet;
use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DI_ENUMSINGLEINF, DI_FLAGSEX_ALLOWEXCLUDEDDRVS, DIINSTALLDRIVER_FLAGS, DIUNINSTALLDRIVER_FLAGS,
    DiInstallDriverW, DiUninstallDriverW, HDEVINFO, INF_STYLE_WIN4, INFCONTEXT, SP_COPY_STYLE,
    SP_DEVINFO_DATA, SP_DEVINSTALL_PARAMS_W, SP_DRVINFO_DATA_V2_W, SP_DRVINSTALL_PARAMS,
    SP_INF_SIGNER_INFO_V2_W, SPDIT_COMPATDRIVER, SPOST_PATH, SetupCloseInfFile, SetupCopyOEMInfW,
    SetupDiBuildDriverInfoList, SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDriverInfoW, SetupDiGetDeviceInstallParamsW, SetupDiGetDriverInstallParamsW,
    SetupDiGetINFClassW, SetupDiOpenDeviceInfoW, SetupDiSetDeviceInstallParamsW,
    SetupFindFirstLineW, SetupFindNextLine, SetupGetFieldCount, SetupGetStringFieldW,
    SetupOpenInfFileW, SetupVerifyInfFileW,
};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, HANDLE, HWND, INVALID_HANDLE_VALUE};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    WinVerifyTrust,
};
use windows::core::{BOOL, GUID, HRESULT, HSTRING, PCWSTR};

use crate::devices::decode;
use crate::error::{Error, Result};
use crate::safety::backup;

/// Comprueba la firma digital de un archivo.
pub fn verify_signature(file: &Path) -> Result<()> {
    let path = HSTRING::from(file);
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        hWVTStateData: HANDLE::default(),
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `path`, `info` y `data` viven hasta la segunda llamada, que
    // libera lo que reservó la primera.
    let status = unsafe {
        let window = HWND::default();
        let status = WinVerifyTrust(window, &mut action, (&raw mut data).cast());
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(window, &mut action, (&raw mut data).cast());
        status
    };
    // Cualquier otro valor es un rechazo, también los positivos.
    if status == 0 {
        Ok(())
    } else {
        let reason = windows::core::Error::from_hresult(HRESULT(status));
        Err(Error::Signature(reason.to_string()))
    }
}

/// Comprueba que el `.cat` del paquete cubre el `.inf` y que está firmado como
/// un driver aprobado por Microsoft. Los demás archivos los comprueba Windows
/// contra el mismo `.cat` al instalar. Devuelve quién lo firmó.
pub fn verify_inf(inf: &Path) -> Result<String> {
    let mut signer = SP_INF_SIGNER_INFO_V2_W {
        cbSize: size_of::<SP_INF_SIGNER_INFO_V2_W>() as u32,
        ..Default::default()
    };
    // SAFETY: las dos estructuras viven durante la llamada y `signer` lleva su
    // tamaño.
    let valid = unsafe { SetupVerifyInfFileW(&HSTRING::from(inf), None, &mut signer) };
    if valid.as_bool() {
        return Ok(decode::fixed_text(&signer.DigitalSigner));
    }
    // También llega aquí una firma que no es de Microsoft, aunque sea válida.
    Err(Error::Signature(
        windows::core::Error::from_thread().to_string(),
    ))
}

/// Clase de los `.inf` de extensión, que se suman al driver en vez de ser uno.
const EXTENSION: GUID = GUID::from_u128(0xe2f8_4ce7_8efa_411c_aa69_9745_4ca4_cb57);

pub fn is_extension(inf: &Path) -> Result<bool> {
    let mut class = GUID::zeroed();
    let mut name = [0; 64];
    // SAFETY: la ruta, `class` y `name` viven durante la llamada.
    unsafe { SetupDiGetINFClassW(&HSTRING::from(inf), &mut class, &mut name, None) }
        .map_err(Error::Windows)?;
    Ok(class == EXTENSION)
}

struct InfFile(*mut c_void);

impl Drop for InfFile {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y solo se libera aquí.
        unsafe { SetupCloseInfFile(self.0) };
    }
}

impl InfFile {
    fn open(inf: &Path) -> Result<Self> {
        // SAFETY: la ruta vive durante la llamada.
        let handle = unsafe { SetupOpenInfFileW(&HSTRING::from(inf), None, INF_STYLE_WIN4, None) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE.0 {
            return Err(Error::Windows(windows::core::Error::from_thread()));
        }
        Ok(Self(handle))
    }

    /// Los valores de cada línea de una sección, sin la clave y con los
    /// `%textos%` ya sustituidos por Windows. Vacío si la sección no existe.
    fn lines(&self, section: &str) -> Result<Vec<Vec<String>>> {
        let mut lines = Vec::new();
        let mut context = INFCONTEXT::default();
        // SAFETY: el archivo sigue abierto y `context` vive durante la llamada.
        let mut more =
            unsafe { SetupFindFirstLineW(self.0, &HSTRING::from(section), None, &mut context) }
                .is_ok();
        while more {
            // SAFETY: `context` es de una línea que Windows acaba de encontrar.
            let count = unsafe { SetupGetFieldCount(&context) };
            lines.push(
                (1..=count)
                    .map(|i| field(&context, i))
                    .collect::<Result<_>>()?,
            );
            let current = context;
            // SAFETY: las dos estructuras viven durante la llamada.
            more = unsafe { SetupFindNextLine(&current, &mut context) }.is_ok();
        }
        Ok(lines)
    }
}

fn field(line: &INFCONTEXT, index: u32) -> Result<String> {
    // Windows no admite campos más largos.
    let mut buffer = vec![0; 4096];
    // SAFETY: `line` es una línea válida y el búfer vive durante la llamada.
    unsafe { SetupGetStringFieldW(line, index, Some(&mut buffer), None) }
        .map_err(Error::Windows)?;
    Ok(decode::fixed_text(&buffer))
}

/// Todos los Hardware ID que menciona el `.inf`, en minúsculas y para cualquier
/// versión de Windows. Un dispositivo sin ninguno de ellos no puede recibirlo,
/// y así no hay que preguntar por cada uno: es lo que más tarda.
pub fn declared_ids(inf: &Path) -> Result<HashSet<String>> {
    let file = InfFile::open(inf)?;
    let mut sections = HashSet::new();
    // `%Fabricante% = Modelos, NTamd64, NTamd64.10.0…`
    for line in file.lines("Manufacturer")? {
        let Some((models, targets)) = line.split_first() else {
            continue;
        };
        sections.insert(models.to_lowercase());
        sections.extend(
            targets
                .iter()
                .map(|t| format!("{models}.{t}").to_lowercase()),
        );
    }
    let mut ids = HashSet::new();
    for section in sections {
        // `%Modelo% = Instalación, HardwareID, CompatibleID…`
        for line in file.lines(&section)? {
            ids.extend(line.iter().skip(1).map(|id| id.to_lowercase()));
        }
    }
    Ok(ids)
}

/// Lo que un `.inf` declara para un dispositivo de este PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub provider: Option<String>,
    pub version: String,
    /// `AAAA-MM-DD`
    pub date: Option<String>,
    /// Qué tan bien encaja; menor es mejor.
    pub rank: u32,
}

struct DeviceSet(HDEVINFO);

impl Drop for DeviceSet {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y solo se libera aquí.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

/// Pregunta a Windows si el `.inf` sirve para el dispositivo, con sus mismas
/// reglas: Hardware ID, arquitectura y versión de Windows. Solo lee.
pub fn candidate(instance_id: &str, inf: &Path) -> Result<Option<Candidate>> {
    let path: Vec<u16> = HSTRING::from(inf).to_vec();
    let mut info = SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };
    let mut params = SP_DEVINSTALL_PARAMS_W {
        cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
        ..Default::default()
    };
    // Una posición queda libre para el cero final.
    if path.len() >= params.DriverPath.len() {
        return Err(Error::NoMatchingInf);
    }
    let mut best: Option<Candidate> = None;
    // SAFETY: todas las estructuras viven durante las llamadas y llevan su
    // tamaño; la lista de drivers se libera con el conjunto.
    unsafe {
        let set = DeviceSet(SetupDiCreateDeviceInfoList(None, None).map_err(Error::Windows)?);
        SetupDiOpenDeviceInfoW(set.0, &HSTRING::from(instance_id), None, 0, Some(&mut info))
            .map_err(Error::Windows)?;
        SetupDiGetDeviceInstallParamsW(set.0, Some(&info), &mut params).map_err(Error::Windows)?;
        params.Flags |= DI_ENUMSINGLEINF;
        params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
        params.DriverPath.fill(0);
        for (slot, unit) in params.DriverPath.iter_mut().zip(path) {
            *slot = unit;
        }
        SetupDiSetDeviceInstallParamsW(set.0, Some(&info), &params).map_err(Error::Windows)?;
        SetupDiBuildDriverInfoList(set.0, Some(&mut info), SPDIT_COMPATDRIVER)
            .map_err(Error::Windows)?;

        for index in 0.. {
            let mut driver = SP_DRVINFO_DATA_V2_W {
                cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            match SetupDiEnumDriverInfoW(set.0, Some(&info), SPDIT_COMPATDRIVER, index, &mut driver)
            {
                Ok(()) => {}
                Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => break,
                Err(e) => return Err(Error::Windows(e)),
            }
            let mut install = SP_DRVINSTALL_PARAMS {
                cbSize: size_of::<SP_DRVINSTALL_PARAMS>() as u32,
                ..Default::default()
            };
            SetupDiGetDriverInstallParamsW(set.0, Some(&info), &driver, &mut install)
                .map_err(Error::Windows)?;
            // Menor es mejor.
            if best.as_ref().is_none_or(|b| install.Rank < b.rank) {
                best = Some(describe(&driver, install.Rank));
            }
        }
    }
    Ok(best)
}

fn describe(driver: &SP_DRVINFO_DATA_V2_W, rank: u32) -> Candidate {
    let date = driver.DriverDate;
    let mut bytes = [0; 8];
    let ticks = (u64::from(date.dwHighDateTime) << 32) | u64::from(date.dwLowDateTime);
    bytes.copy_from_slice(&ticks.to_le_bytes());
    Candidate {
        provider: Some(decode::fixed_text(&driver.ProviderName)).filter(|p| !p.is_empty()),
        version: version(driver.DriverVersion),
        date: decode::filetime_date(&bytes),
        rank,
    }
}

/// Cuatro números de 16 bits en uno de 64.
fn version(packed: u64) -> String {
    let part = |shift: u32| (packed >> shift) & 0xFFFF;
    format!("{}.{}.{}.{}", part(48), part(32), part(16), part(0))
}

/// Añade el driver a Windows y lo instala donde sea mejor que el actual. Sin
/// forzar: si Windows prefiere el que hay, es un error y nada cambia. Devuelve
/// si hace falta reiniciar.
pub fn install(inf: &Path) -> Result<bool> {
    let mut reboot = BOOL::default();
    // SAFETY: la ruta y `reboot` viven durante la llamada. Sin ventana dueña.
    unsafe {
        DiInstallDriverW(
            None,
            &HSTRING::from(inf),
            DIINSTALLDRIVER_FLAGS(0),
            Some(&mut reboot),
        )
    }
    .map_err(|e| {
        if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() {
            Error::NotApplied
        } else {
            Error::Install(e)
        }
    })?;
    Ok(reboot.as_bool())
}

/// Añade el driver al almacén de Windows sin ponérselo a ningún dispositivo. Si
/// ya estaba, no pasa nada.
pub fn stage(inf: &Path) -> Result<()> {
    let inf = HSTRING::from(inf);
    // SAFETY: las cadenas viven durante la llamada y no se pide el nombre nuevo.
    unsafe {
        SetupCopyOEMInfW(
            &inf,
            PCWSTR::null(),
            SPOST_PATH,
            SP_COPY_STYLE(0),
            None,
            None,
            None,
        )
    }
    .map_err(Error::Install)
}

/// Quita un driver de fabricante (`oem12.inf`) de los dispositivos que lo usan,
/// que pasan al mejor de los que quedan, y del almacén. Devuelve si hace falta
/// reiniciar.
pub fn uninstall(inf: &str) -> Result<bool> {
    let path = backup::stored_inf(inf)?;
    let mut reboot = BOOL::default();
    // SAFETY: la ruta y `reboot` viven durante la llamada. Sin ventana dueña.
    unsafe {
        DiUninstallDriverW(
            None,
            &HSTRING::from(path.as_path()),
            DIUNINSTALLDRIVER_FLAGS(0),
            Some(&mut reboot),
        )
    }
    .map_err(Error::Uninstall)?;
    Ok(reboot.as_bool())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_empaquetada() {
        assert_eq!(version(0x0005_006C_0000_19B3), "5.108.0.6579");
    }

    #[test]
    fn un_archivo_sin_firma_se_rechaza() {
        let file = std::env::temp_dir().join(format!("driverpilot-firma-{}", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let unsigned = verify_signature(&file);
        let inf = file.with_extension("inf");
        std::fs::write(&inf, "[Version]\r\nSignature=\"$WINDOWS NT$\"\r\n").unwrap();
        let unsigned_inf = verify_inf(&inf);
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_file(&inf).unwrap();
        assert!(matches!(unsigned, Err(Error::Signature(_))));
        assert!(matches!(unsigned_inf, Err(Error::Signature(_))));
    }
}
