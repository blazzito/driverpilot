//! Tipos que comparten los módulos y la interfaz (`src/lib/api.ts`).

use serde::{Deserialize, Serialize};

/// Grupo con el que se muestra un dispositivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Chipset,
    Graphics,
    Network,
    Audio,
    Storage,
    Usb,
    Bluetooth,
    Input,
    Other,
}

/// Driver que usa ahora un dispositivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledDriver {
    pub provider: Option<String>,
    pub version: Option<String>,
    /// Fecha de DriverVer, `AAAA-MM-DD`.
    pub date: Option<String>,
    pub inf_name: Option<String>,
    /// ID del dispositivo con el que Windows eligió este driver.
    pub matching_id: Option<String>,
    /// Rango que le dio PnP (menor = mejor).
    pub rank: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub instance_id: String,
    pub name: String,
    pub class: Option<String>,
    pub manufacturer: Option<String>,
    pub enumerator: Option<String>,
    pub category: Category,
    /// Hardware real, no un dispositivo virtual o de software. Sirve para
    /// filtrar la lista, no para decidir dónde buscar: algunos componentes de
    /// software (p. ej. `SWC\VEN_0E8D…`) también tienen drivers en el Catalog.
    pub physical: bool,
    /// Del más específico al más general, en el orden que da Windows.
    pub hardware_ids: Vec<String>,
    pub compatible_ids: Vec<String>,
    pub driver: Option<InstalledDriver>,
    /// Código `CM_PROB_*`, si Windows informa de un problema.
    pub problem: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    WindowsUpdate,
    Catalog,
}

/// Driver que una fuente ofrece para este PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverOffer {
    pub source: Source,
    pub update_id: String,
    pub revision: i32,
    pub title: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub class: Option<String>,
    /// Windows Update no informa la versión: se toma del título, si está.
    pub version: Option<String>,
    /// Fecha de DriverVer, `AAAA-MM-DD`.
    pub date: Option<String>,
    /// Descarga máxima, en bytes.
    pub size: Option<u64>,
    /// Windows la lista como opcional: no la instalaría por su cuenta.
    pub optional: bool,
    pub hardware_ids: Vec<String>,
    /// `instance_id` de los dispositivos locales a los que corresponde.
    pub device_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WuSearchResult {
    pub offers: Vec<DriverOffer>,
    /// Windows Update avisó de errores: puede faltar alguno.
    pub partial: bool,
    /// Se activó para buscar y no se pudo volver a deshabilitar.
    pub service_left_on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StartType {
    Automatic,
    Manual,
    Disabled,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WuState {
    Active,
    Paused,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WuStatus {
    pub state: WuState,
    pub start_type: StartType,
    pub running: bool,
    /// Una directiva bloquea el acceso a Windows Update.
    pub blocked_by_policy: bool,
    /// Una directiva excluye los drivers (`ExcludeWUDriversInQualityUpdate`).
    pub drivers_excluded: bool,
    /// Servidor WSUS de una organización, si se usa en lugar de Microsoft.
    pub wsus_server: Option<String>,
    /// Fin de la pausa, en UTC (`AAAA-MM-DDTHH:MM:SSZ`).
    pub paused_until: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogResult {
    pub offers: Vec<DriverOffer>,
    /// Dispositivos distintos consultados.
    pub searched: usize,
    /// De ellos, cuántos no se pudieron consultar.
    pub failed: usize,
    /// En cuántos había más fichas de las que se revisan.
    pub truncated: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// Más nuevo que el instalado, y Windows lo preferiría.
    Recommended,
    /// Declara un ID más específico, pero es más antiguo: solo informativo.
    OlderMoreSpecific,
}

/// Regla del usuario que excluye una propuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExclusionReason {
    NvidiaDisplay,
    NvidiaAudio,
    Firmware,
    Provider,
    Device,
}

/// El mejor driver encontrado para uno o varios dispositivos iguales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub verdict: Verdict,
    pub offer: DriverOffer,
    /// Todas las fuentes que tienen esta misma versión.
    pub sources: Vec<Source>,
    /// ID del dispositivo que declara el driver.
    pub matched_id: String,
    /// `true` si es un Hardware ID; `false` si es un ID compatible.
    pub exact: bool,
    pub device_ids: Vec<String>,
    /// No se debe ofrecer, y por qué.
    pub excluded: Option<ExclusionReason>,
}
