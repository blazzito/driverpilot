//! Qué IDs vale la pena buscar. Lógica pura.

use crate::matching;
use crate::model::Device;

/// Identificadores genéricos de Windows: no son de un fabricante.
const GENERIC_VENDORS: &[&str] = &["PNP", "ACPI", "MSFT"];

/// `true` si el ID nombra un modelo concreto de un fabricante, y no una clase
/// de dispositivos ("cualquier controladora USB").
fn is_specific(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    let Some((bus, rest)) = id.split_once('\\') else {
        return false;
    };
    let tokens: Vec<&str> = rest.split('&').collect();
    let find = |prefix: &str| tokens.iter().find_map(|t| t.strip_prefix(prefix));
    // Dispositivos creados por un programa, que trae su propio driver.
    if bus == "ROOT" {
        return false;
    }
    // Variantes que nadie publica solas: audio descrito por su controladora, y
    // modelo más clase de dispositivo.
    if tokens
        .iter()
        .any(|t| t.starts_with("CTLR_") || t.starts_with("CC_"))
    {
        return false;
    }
    // La forma larga de ACPI: los drivers usan la corta, que también está.
    if bus == "ACPI" && tokens.len() > 1 {
        return false;
    }
    if let Some(vendor) = find("VEN_") {
        let model = ["DEV_", "SID_", "AID_", "PID_"]
            .iter()
            .any(|p| find(p).is_some());
        return model && !GENERIC_VENDORS.contains(&vendor);
    }
    if find("VID_").is_some() {
        return find("PID_").is_some();
    }
    match bus {
        // Forma corta: 3 o 4 letras de fabricante y 4 cifras hexadecimales.
        "ACPI" if tokens.len() == 1 && rest.is_ascii() && (7..=8).contains(&rest.len()) => {
            let (vendor, model) = rest.split_at(rest.len() - 4);
            vendor.bytes().all(|b| b.is_ascii_alphanumeric())
                && model.bytes().all(|b| b.is_ascii_hexdigit())
                && !GENERIC_VENDORS.contains(&vendor)
        }
        "MONITOR" => tokens.len() == 1 && rest.len() == 7,
        _ => false,
    }
}

/// Qué buscar para un dispositivo. El Catalog limita mucho las búsquedas, así
/// que son las mínimas.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// Los IDs más generales. El buscador compara por texto: aquí están
    /// también los resultados de todas las variantes más específicas.
    pub gates: Vec<String>,
    /// El ID de esta placa en concreto, por si lo general no cabe en la
    /// primera página.
    pub board: Option<String>,
    /// Hay IDs más específicos que el del driver actual.
    pub better_id: bool,
}

/// `None` si no hay nada que buscar. Los IDs menos específicos que el del
/// driver actual se omiten: Windows no los preferiría.
pub fn plan(device: &Device) -> Option<Plan> {
    let installed = matching::installed_position(device);
    let ids: Vec<(usize, String)> = matching::device_ids(device)
        .enumerate()
        .take_while(|(position, _)| *position <= installed)
        .filter(|(_, id)| is_specific(id))
        .map(|(position, id)| (position, id.to_ascii_uppercase()))
        .collect();
    let better_id = ids.first()?.0 < installed;

    let mut gates: Vec<String> = ids
        .iter()
        .filter(|(_, id)| !ids.iter().any(|(_, other)| extends(id, other)))
        .map(|(_, id)| without_usb_bus(id))
        .collect();
    gates.dedup();
    let board = ids
        .iter()
        .find(|(_, id)| id.contains("SUBSYS_"))
        .map(|(_, id)| without_revision(id))
        .filter(|id| !gates.contains(id));
    Some(Plan {
        gates,
        board,
        better_id,
    })
}

fn without_revision(id: &str) -> String {
    let tokens: Vec<&str> = id.split('&').filter(|t| !t.starts_with("REV_")).collect();
    tokens.join("&")
}

/// Un aparato USB aparece como varios dispositivos (USB, HID…) con el mismo
/// fabricante y producto: sin el bus, una consulta sirve para todos.
fn without_usb_bus(id: &str) -> String {
    let part = |prefix: &str| id.split(['\\', '&']).find(|t| t.starts_with(prefix));
    match (part("VID_"), part("PID_")) {
        (Some(vendor), Some(product)) => format!("{vendor}&{product}"),
        _ => id.to_owned(),
    }
}

/// `true` si `id` es `general` con más detalles.
fn extends(id: &str, general: &str) -> bool {
    let tokens = |s: &str| -> Vec<String> { s.split(['\\', '&']).map(str::to_owned).collect() };
    let (id, general) = (tokens(id), tokens(general));
    id.len() > general.len() && general.iter().all(|t| id.contains(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, InstalledDriver};

    fn device(ids: &[&str], matching: Option<&str>) -> Device {
        Device {
            instance_id: String::new(),
            name: String::new(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category: Category::Other,
            physical: true,
            hardware_ids: ids.iter().map(|s| (*s).to_owned()).collect(),
            compatible_ids: vec![],
            driver: matching.map(|id| InstalledDriver {
                provider: None,
                version: None,
                date: None,
                inf_name: None,
                matching_id: Some(id.to_owned()),
                rank: None,
            }),
            problem: None,
        }
    }

    #[test]
    fn distingue_modelos_de_clases() {
        for id in [
            r"PCI\VEN_10EC&DEV_8126",
            r"USB\VID_0489&PID_E14F&MI_00",
            r"SWC\VEN_0E8D&SID_0001",
            r"HDAUDIO\FUNC_01&VEN_10DE&DEV_00A5",
            r"ACPI\AMDI0030",
            r"MONITOR\XMI2001",
        ] {
            assert!(is_specific(id), "{id}");
        }
        for id in [
            r"PCI\CC_0403",
            r"PCI\VEN_1022&CC_0C03",
            r"USB\Class_E0&SubClass_01",
            r"ACPI\VEN_PNP&DEV_0C0C",
            r"ACPI\PNP0C0C",
            r"ROOT\VEN_SSGG&DEV_0001",
            r"ACPI\MSFT0101",
            r"ACPI\VEN_AMDI&DEV_0030",
            r"PCI\VEN_1002&DEV_164E&CC_0300",
            r"ACPI\FixedButton",
            r"HID_DEVICE_SYSTEM_MOUSE",
            r"HDAUDIO\FUNC_01&CTLR_VEN_10DE&VEN_10DE&DEV_00A5",
            "",
        ] {
            assert!(!is_specific(id), "{id}");
        }
    }

    #[test]
    fn una_sola_consulta_descarta_todas_las_variantes() {
        let d = device(
            &[
                r"PCI\VEN_10EC&DEV_8126&SUBSYS_7E711462&REV_01",
                r"PCI\VEN_10EC&DEV_8126&SUBSYS_7E711462",
                r"PCI\VEN_10EC&DEV_8126&REV_01",
                r"PCI\VEN_10EC&DEV_8126",
                r"PCI\CC_0200",
            ],
            Some(r"PCI\CC_0200"),
        );
        let plan = plan(&d).unwrap();
        assert_eq!(plan.gates, [r"PCI\VEN_10EC&DEV_8126"]);
        let board = r"PCI\VEN_10EC&DEV_8126&SUBSYS_7E711462";
        assert_eq!(plan.board.as_deref(), Some(board));
        assert!(plan.better_id);
    }

    #[test]
    fn usb_y_hid_comparten_consulta() {
        let gates = |id| plan(&device(&[id], None)).unwrap().gates;
        let usb = gates(r"USB\VID_0B05&PID_1B84&REV_0100&MI_03");
        assert_eq!(usb, ["VID_0B05&PID_1B84"]);
        assert_eq!(gates(r"HID\VID_0B05&PID_1B84&Col01"), usb);
    }

    #[test]
    fn no_busca_ids_peores_que_el_actual() {
        let d = device(
            &[r"PCI\VEN_10EC&DEV_8126&REV_01", r"PCI\VEN_10EC&DEV_8126"],
            Some(r"pci\ven_10ec&dev_8126&rev_01"),
        );
        let only = plan(&d).unwrap();
        assert_eq!(only.gates, [r"PCI\VEN_10EC&DEV_8126&REV_01"]);
        assert!(!only.better_id);
        assert_eq!(plan(&device(&[r"PCI\CC_0200"], None)), None);
    }
}
