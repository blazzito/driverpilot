//! Puntos de restauración de Windows.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_INVALID_DATATYPE, ERROR_SERVICE_DISABLED, ERROR_SUCCESS,
    ERROR_TIMEOUT,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Restore::{
    BEGIN_SYSTEM_CHANGE, DEVICE_DRIVER_INSTALL, END_SYSTEM_CHANGE, RESTOREPOINTINFO_EVENT_TYPE,
    RESTOREPOINTINFOW, SRSetRestorePointW, STATEMGRSTATUS,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WBEM_S_TIMEDOUT, WbemLocator,
};
use windows::core::{BSTR, IUnknown, PCWSTR, Param, w};
use windows_registry::{LOCAL_MACHINE, Type};

use super::{Turn, begin, is_elevated, store};
use crate::com::Com;
use crate::error::{Error, Result};

const SETTINGS: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore";
/// Unidades protegidas. Solo lo puede leer un administrador.
const PROTECTED: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SPP\Clients";
const PROTECTED_VALUE: &str = "{09F7EDC5-294E-4180-AF6A-FB0E6A0E9513}";
const WMI_TIMEOUT_MS: i32 = 30_000;
const FREQUENCY: &str = "SystemRestorePointCreationFrequency";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Protection {
    On,
    Off,
    /// Una directiva la desactiva: no se puede activar desde Windows.
    BlockedByPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePoint {
    pub sequence: u32,
    pub description: String,
    /// UTC, `AAAA-MM-DDTHH:MM:SSZ`
    pub created: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreStatus {
    pub elevated: bool,
    pub protection: Protection,
    /// Los que tiene Windows, del más reciente al más antiguo. `None` si no se
    /// pueden leer, p. ej. sin permisos de administrador.
    pub points: Option<Vec<RestorePoint>>,
}

pub fn status() -> RestoreStatus {
    let elevated = is_elevated();
    let points = elevated
        .then(|| list().inspect_err(|e| tracing::warn!("puntos de restauración: {e}")))
        .and_then(Result::ok);
    RestoreStatus {
        elevated,
        protection: protection(),
        points,
    }
}

fn protection() -> Protection {
    let number = |path: &str, name: &str| LOCAL_MACHINE.open(path).ok()?.get_u32(name).ok();
    if number(POLICY, "DisableSR") == Some(1) {
        return Protection::BlockedByPolicy;
    }
    let drives = LOCAL_MACHINE
        .open(PROTECTED)
        .and_then(|key| key.get_multi_string(PROTECTED_VALUE))
        .ok();
    let on = match drives {
        Some(drives) => protects_system(&drives, &system_drive()),
        None => number(SETTINGS, "RPSessionInterval") == Some(1),
    };
    if on { Protection::On } else { Protection::Off }
}

fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
}

/// Cada unidad protegida es `\\?\Volume{…}\:(C%3A)`.
fn protects_system(drives: &[String], system: &str) -> bool {
    let mark = format!("({})", system.replace(':', "%3A")).to_ascii_uppercase();
    drives
        .iter()
        .any(|d| d.to_ascii_uppercase().contains(&mark))
}

/// Crea un punto de restauración y comprueba que Windows lo guardó. Puede
/// tardar un minuto o más: llamar en un hilo aparte.
pub fn create(description: &str) -> Result<RestorePoint> {
    create_in(&begin()?, description)
}

/// Con el turno ya reservado.
pub(crate) fn create_in(turn: &Turn, description: &str) -> Result<RestorePoint> {
    if protection() != Protection::On {
        return Err(Error::ProtectionOff);
    }
    let previous = list()?.first().map_or(0, |p| p.sequence);
    let sequence = {
        let _limit = FrequencyLimit::lift(&turn.root)?;
        let sequence = notify(BEGIN_SYSTEM_CHANGE, 0, description)?;
        // Cierra el "cambio" que la API obliga a abrir. El punto ya existe.
        if let Err(e) = notify(END_SYSTEM_CHANGE, sequence, description) {
            tracing::warn!("no se pudo cerrar el punto de restauración: {e}");
        }
        sequence
    };
    // La API dice que sí aunque Windows decida no crearlo: se busca en la lista.
    for _ in 0..10 {
        // Un fallo suelto al leer no significa que el punto no exista.
        let points = list().unwrap_or_else(|e| {
            tracing::warn!("{e}");
            Vec::new()
        });
        let found = points
            .into_iter()
            .find(|p| i64::from(p.sequence) == sequence && p.sequence > previous);
        if let Some(point) = found {
            tracing::info!(sequence, "punto de restauración creado");
            return Ok(point);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(Error::RestorePointMissing)
}

fn notify(event: RESTOREPOINTINFO_EVENT_TYPE, sequence: i64, description: &str) -> Result<i64> {
    let info = RESTOREPOINTINFOW {
        dwEventType: event,
        dwRestorePtType: DEVICE_DRIVER_INSTALL,
        llSequenceNumber: sequence,
        szDescription: fixed(description),
    };
    let mut status = STATEMGRSTATUS::default();
    // SAFETY: las dos estructuras viven durante la llamada.
    let ok = unsafe { SRSetRestorePointW(&info, &mut status) }.as_bool();
    // Copias: la estructura está empaquetada y no admite referencias.
    let (code, sequence) = (status.nStatus, status.llSequenceNumber);
    match code {
        ERROR_SERVICE_DISABLED => Err(Error::ProtectionOff),
        ERROR_SUCCESS if ok => Ok(sequence),
        _ => Err(Error::RestorePoint(code.0)),
    }
}

/// Texto de longitud fija, terminado en cero.
fn fixed<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0; N];
    for (slot, unit) in out.iter_mut().zip(text.encode_utf16().take(N - 1)) {
        *slot = unit;
    }
    out
}

/// Windows ignora un punto si ya hay otro de las últimas 24 horas. Microsoft
/// documenta este valor del registro para los programas que necesitan crear el
/// suyo: se pone a 0 mientras se crea y después queda como estaba.
struct FrequencyLimit {
    original: Original,
    journal: PathBuf,
}

/// Minutos entre puntos. `None`: el valor no existía.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Original {
    minutes: Option<u32>,
}

impl FrequencyLimit {
    /// `None` si ya no había límite.
    fn lift(root: &Path) -> Result<Option<Self>> {
        let original = Original::read().map_err(Error::Windows)?;
        if original.minutes == Some(0) {
            return Ok(None);
        }
        // Primero se anota: si la app se cierra de golpe, `recover` lo repone.
        let journal = journal(root);
        serde_json::to_vec(&original)
            .map_err(std::io::Error::other)
            .and_then(|json| store::write_atomic(&journal, &json))
            .map_err(|e| Error::io("anotar el ajuste de restauración", e))?;
        let limit = Self { original, journal };
        Original { minutes: Some(0) }
            .write()
            .map_err(Error::Windows)?;
        Ok(Some(limit))
    }
}

impl Drop for FrequencyLimit {
    fn drop(&mut self) {
        put_back(self.original, &self.journal);
    }
}

impl Original {
    /// Falla si el valor no es del tipo documentado: no se podría reponer igual.
    fn read() -> windows::core::Result<Self> {
        let key = LOCAL_MACHINE.open(SETTINGS)?;
        let minutes = match key.get_type(FREQUENCY) {
            Ok(Type::U32) => Some(key.get_u32(FREQUENCY)?),
            Ok(_) => return Err(ERROR_INVALID_DATATYPE.into()),
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => None,
            Err(e) => return Err(e),
        };
        Ok(Self { minutes })
    }

    fn write(self) -> windows::core::Result<()> {
        let key = LOCAL_MACHINE.options().read().write().open(SETTINGS)?;
        match self.minutes {
            Some(minutes) => key.set_u32(FREQUENCY, minutes),
            None => match key.remove_value(FREQUENCY) {
                // Ya no estaba: es lo que se quería.
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
                result => result,
            },
        }
    }
}

fn journal(root: &Path) -> PathBuf {
    root.join("restore-frequency.json")
}

/// La nota solo se borra si el valor quedó repuesto.
fn put_back(original: Original, journal: &Path) {
    match original.write() {
        Ok(()) => {
            if let Err(e) = std::fs::remove_file(journal) {
                tracing::warn!("no se pudo borrar {}: {e}", journal.display());
            }
        }
        Err(e) => tracing::error!("no se pudo reponer {FREQUENCY}: {e}"),
    }
}

/// Repone el ajuste si la app se cerró de golpe mientras creaba un punto.
/// Llamar al arrancar.
pub fn recover() {
    // Sin la carpeta no puede haber nota, y no hace falta crearla.
    if !is_elevated() || !matches!(store::existing(), Ok(Some(_))) {
        return;
    }
    // Si otra copia está trabajando, la nota es suya.
    let Ok(turn) = begin() else { return };
    let journal = journal(&turn.root);
    let Ok(json) = std::fs::read(&journal) else {
        return;
    };
    match serde_json::from_slice(&json) {
        Ok(original) => {
            tracing::warn!("reponiendo {FREQUENCY} tras un cierre inesperado");
            put_back(original, &journal);
        }
        Err(e) => tracing::error!("nota de restauración ilegible: {e}"),
    }
}

/// Los puntos que tiene Windows, del más reciente al más antiguo. La API de
/// restauración no los enumera: se leen por WMI, en un hilo propio para COM.
fn list() -> Result<Vec<RestorePoint>> {
    let mut points = std::thread::spawn(|| {
        let _com = Com::init()?;
        query()
    })
    .join()
    .map_err(|_| Error::RestoreThread)?
    .map_err(Error::RestoreList)?;
    points.sort_by_key(|p| std::cmp::Reverse(p.sequence));
    Ok(points)
}

/// WMI pide actuar con la identidad del usuario y cifrar la conexión.
fn authenticate(proxy: impl Param<IUnknown>) -> windows::core::Result<()> {
    const RPC_C_AUTHN_WINNT: u32 = 10;
    const RPC_C_AUTHZ_NONE: u32 = 0;
    // SAFETY: `proxy` es un objeto COM vivo de este hilo.
    unsafe {
        CoSetProxyBlanket(
            proxy,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
    }
}

fn query() -> windows::core::Result<Vec<RestorePoint>> {
    let none = BSTR::new();
    let mut points = Vec::new();
    // SAFETY: COM está inicializado en este hilo y los objetos se sueltan al
    // volver, antes de cerrarlo.
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let services = locator.ConnectServer(
            &BSTR::from(r"ROOT\DEFAULT"),
            &none,
            &none,
            &none,
            0,
            &none,
            None,
        )?;
        authenticate(&services)?;
        let rows = services.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT SequenceNumber, Description, CreationTime FROM SystemRestore"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        authenticate(&rows)?;
        loop {
            let mut row = [None];
            let mut returned = 0;
            let status = rows.Next(WMI_TIMEOUT_MS, &mut row, &mut returned);
            status.ok()?;
            // Agotar el tiempo no cuenta como error para COM.
            if status.0 == WBEM_S_TIMEDOUT.0 {
                return Err(ERROR_TIMEOUT.into());
            }
            let [Some(row)] = row else { break };
            // WMI entrega los `uint32` como `i32`.
            let Ok(sequence) = i32::try_from(&property(&row, w!("SequenceNumber"))?) else {
                continue;
            };
            points.push(RestorePoint {
                sequence: sequence.cast_unsigned(),
                description: text(&row, w!("Description"))?,
                created: iso_from_wmi(&text(&row, w!("CreationTime"))?),
            });
        }
    }
    Ok(points)
}

fn property(row: &IWbemClassObject, name: PCWSTR) -> windows::core::Result<VARIANT> {
    let mut value = VARIANT::default();
    // SAFETY: `value` empieza vacío y vive durante la llamada, igual que `name`.
    unsafe { row.Get(name, 0, &mut value, None, None) }?;
    Ok(value)
}

/// Vacío si no es un texto.
fn text(row: &IWbemClassObject, name: PCWSTR) -> windows::core::Result<String> {
    Ok(BSTR::try_from(&property(row, name)?)
        .map(|s| s.to_string())
        .unwrap_or_default())
}

/// `20261213170405.000000-000`, siempre en UTC, a `2026-12-13T17:04:05Z`.
fn iso_from_wmi(text: &str) -> Option<String> {
    let digits = text.get(..14)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let part = |from: usize, to: usize| digits.get(from..to);
    Some(format!(
        "{}-{}-{}T{}:{}:{}Z",
        part(0, 4)?,
        part(4, 6)?,
        part(6, 8)?,
        part(8, 10)?,
        part(10, 12)?,
        part(12, 14)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unidad_del_sistema_protegida() {
        let c = [r"\\?\Volume{6a36ab4a-d43d-4747-8c25-a5194448c8de}\:(C%3A)".to_owned()];
        assert!(protects_system(&c, "C:"));
        assert!(!protects_system(&c, "D:"));
        assert!(!protects_system(&[], "C:"));
    }

    #[test]
    fn fechas_de_wmi() {
        assert_eq!(
            iso_from_wmi("20261213170405.000000-000").as_deref(),
            Some("2026-12-13T17:04:05Z")
        );
        assert_eq!(iso_from_wmi(""), None);
        assert_eq!(iso_from_wmi("********170405"), None);
    }

    #[test]
    fn la_descripcion_se_recorta_y_termina_en_cero() {
        assert_eq!(fixed::<4>("abcdef"), [97, 98, 99, 0]);
        assert_eq!(fixed::<4>("a"), [97, 0, 0, 0]);
    }
}
