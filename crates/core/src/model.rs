//! Tipos que comparten los módulos y la interfaz (`src/lib/api.ts`).

use serde::Serialize;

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
