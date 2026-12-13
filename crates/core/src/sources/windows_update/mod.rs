//! Drivers que ofrece Windows Update.

mod agent;
mod install;

pub use install::install;

use crate::error::{Error, Result};
use crate::model::{Device, WuSearchResult, WuState};
use crate::{devices, safety, wu_service};

/// Busca drivers para este PC. Puede tardar minutos: llamar en un hilo aparte.
///
/// Si el servicio está detenido pero no deshabilitado, Windows lo inicia solo.
/// Si está deshabilitado devuelve `WuDisabled` sin intentar nada, salvo que el
/// usuario haya aceptado activarlo mientras dura (`enable`).
pub fn search(enable: bool) -> Result<WuSearchResult> {
    if wu_service::status()?.state != WuState::Disabled {
        return run();
    }
    if !enable {
        return Err(Error::WuDisabled);
    }
    let turn = safety::begin()?;
    let service = wu_service::enable_temporarily(&turn)?;
    let mut result = run();
    // Lo encontrado vale igual; que el servicio quedara activado se avisa.
    if let Some(Err(e)) = service.map(wu_service::Enabled::restore) {
        match &mut result {
            Ok(found) => found.service_left_on = true,
            Err(_) => return Err(e),
        }
    }
    result
}

fn run() -> Result<WuSearchResult> {
    // Hilo propio: COM se inicializa y se cierra con él, sin afectar a los
    // hilos que comparte el resto de la app.
    let mut result = std::thread::spawn(agent::search)
        .join()
        .map_err(|_| Error::WuThread)??;

    let devices = devices::list_present()?;
    for offer in &mut result.offers {
        offer.version = version_in_title(&offer.title);
        offer.device_ids = matching_devices(&offer.hardware_ids, &devices);
    }
    result.offers.sort_by_cached_key(|o| o.title.to_lowercase());
    tracing::info!(
        total = result.offers.len(),
        partial = result.partial,
        "búsqueda en Windows Update terminada"
    );
    Ok(result)
}

/// Dispositivos que declaran alguno de esos IDs, como Hardware ID o compatible.
fn matching_devices(ids: &[String], devices: &[Device]) -> Vec<String> {
    devices
        .iter()
        .filter(|d| {
            d.hardware_ids
                .iter()
                .chain(&d.compatible_ids)
                .any(|own| ids.iter().any(|id| id.eq_ignore_ascii_case(own)))
        })
        .map(|d| d.instance_id.clone())
        .collect()
}

/// El título suele llevar la versión: "Realtek - Net - 10.50.511.2021" o
/// "Mediatek Inc. MEDIA Driver Update (1.8.0.53)".
fn version_in_title(title: &str) -> Option<String> {
    title
        .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ','))
        .rfind(|word| {
            let parts: Vec<_> = word.split('.').collect();
            (3..=4).contains(&parts.len())
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Category;

    #[test]
    fn version_del_titulo() {
        let v = |t| version_in_title(t);
        assert_eq!(
            v("Realtek - Net - 10.50.511.2021").as_deref(),
            Some("10.50.511.2021")
        );
        assert_eq!(
            v("Mediatek Inc. MEDIA Driver Update (1.8.0.53)").as_deref(),
            Some("1.8.0.53")
        );
        assert_eq!(v("Logitech driver update for HID 2.0"), None);
        assert_eq!(v("Intel - 1.2..3"), None);
    }

    #[test]
    fn relaciona_por_id_sin_distinguir_mayusculas() {
        let device = |id: &str, hw: &str, compatible: &str| Device {
            instance_id: id.into(),
            name: id.into(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category: Category::Other,
            physical: true,
            hardware_ids: vec![hw.into()],
            compatible_ids: vec![compatible.into()],
            driver: None,
            problem: None,
        };
        let devices = [
            device(
                "a",
                r"PCI\VEN_10EC&DEV_8126&REV_01",
                r"PCI\VEN_10EC&DEV_8126",
            ),
            device("b", r"USB\VID_0489&PID_E14F", r"USB\Class_E0"),
        ];
        let ids = |s: &str| matching_devices(&[s.to_owned()], &devices);
        assert_eq!(ids(r"pci\ven_10ec&dev_8126"), ["a"]);
        assert_eq!(ids(r"USB\VID_0489&PID_E14F"), ["b"]);
        assert!(ids(r"PCI\VEN_8086").is_empty());
    }
}
