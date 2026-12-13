//! Qué driver es mejor para cada dispositivo. Lógica pura.
//!
//! Imita el orden de Windows (PnP): primero lo específico que es el ID que
//! declara el driver, luego la fecha de DriverVer y por último la versión. Y
//! añade reglas propias: nunca recomendar algo más antiguo que lo instalado ni
//! cambiar un driver del fabricante por uno genérico de Microsoft.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::model::{
    Device, DriverOffer, ExclusionReason, InstalledDriver, Proposal, Source, Verdict,
};
use crate::safety::exclusions::Exclusions;

/// Intel pone esta fecha a propósito en drivers que solo dan nombre al
/// dispositivo. No dice nada de su antigüedad.
const INTEL_PLACEHOLDER: &str = "1968-07-18";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub verdict: Verdict,
    /// Posición del ID en la lista del dispositivo: 0 es el más específico.
    pub position: usize,
}

/// IDs del dispositivo, del más específico al más general.
pub fn device_ids(device: &Device) -> impl Iterator<Item = &String> {
    device.hardware_ids.iter().chain(&device.compatible_ids)
}

/// Posición del ID con el que se eligió el driver actual. Sin driver, cualquier
/// ID es mejor. Si no se reconoce, se supone el mejor, para no arriesgar.
pub fn installed_position(device: &Device) -> usize {
    let Some(driver) = &device.driver else {
        return usize::MAX;
    };
    driver
        .matching_id
        .as_ref()
        .and_then(|id| device_ids(device).position(|own| own.eq_ignore_ascii_case(id)))
        .unwrap_or(0)
}

/// `None` si el driver no sirve para el dispositivo o no mejora el actual.
pub fn judge(device: &Device, offer: &DriverOffer) -> Option<Match> {
    // Las extensiones se suman al driver en vez de sustituirlo: no se comparan
    // con lo instalado.
    if mentions(offer, "extension") {
        return None;
    }
    let position = device_ids(device).position(|own| {
        offer
            .hardware_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(own))
    })?;
    let recommended = Match {
        verdict: Verdict::Recommended,
        position,
    };
    let Some(installed) = &device.driver else {
        return Some(recommended);
    };
    let installed_position = installed_position(device);
    if position > installed_position
        || (is_microsoft(offer.provider.as_deref()) && !is_microsoft(installed.provider.as_deref()))
    {
        return None;
    }
    match age(installed, offer) {
        Age::Newer => Some(recommended),
        Age::Older if position < installed_position => Some(Match {
            verdict: Verdict::OlderMoreSpecific,
            position,
        }),
        _ => None,
    }
}

/// Firmware, incluida la BIOS: Windows lo reparte como si fuera un driver.
pub fn is_firmware(device: &Device, offer: &DriverOffer) -> bool {
    mentions(offer, "firmware")
        || device
            .class
            .as_deref()
            .is_some_and(|class| class.eq_ignore_ascii_case("firmware"))
}

/// El título o la clase tienen esa palabra.
pub fn mentions(offer: &DriverOffer, word: &str) -> bool {
    [Some(offer.title.as_str()), offer.class.as_deref()]
        .into_iter()
        .flatten()
        .flat_map(|text| text.split(|c: char| !c.is_alphanumeric()))
        .any(|w| w.eq_ignore_ascii_case(word))
}

#[derive(Debug, PartialEq, Eq)]
enum Age {
    Newer,
    Same,
    Older,
    Unknown,
}

fn age(installed: &InstalledDriver, offer: &DriverOffer) -> Age {
    let real = |date: &Option<String>| date.clone().filter(|d| d != INTEL_PLACEHOLDER);
    let by_date = real(&offer.date)
        .zip(real(&installed.date))
        .map(|(new, old)| new.cmp(&old));
    // Cada fabricante numera a su manera: entre distintos no dice nada.
    let by_version = same_provider(installed.provider.as_deref(), offer.provider.as_deref())
        .then(|| compare_versions(offer.version.as_deref()?, installed.version.as_deref()?))
        .flatten();

    match (by_date, by_version) {
        (_, Some(Ordering::Equal)) => Age::Same,
        // Con fecha y versión, tienen que estar de acuerdo.
        (Some(Ordering::Less), _) | (_, Some(Ordering::Less)) => Age::Older,
        (_, Some(Ordering::Greater)) | (Some(Ordering::Greater), None) => Age::Newer,
        (Some(Ordering::Equal), None) => Age::Same,
        (None, None) => Age::Unknown,
    }
}

/// Compara `a.b.c.d` por números. `None` si alguna no es una versión.
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let parse = |v: &str| -> Option<Vec<u64>> {
        let mut parts = v
            .split('.')
            .map(|p| p.trim().parse().ok())
            .collect::<Option<Vec<u64>>>()?;
        while parts.last() == Some(&0) {
            parts.pop();
        }
        Some(parts)
    };
    Some(parse(a)?.cmp(&parse(b)?))
}

/// "MediaTek, Inc." y "Mediatek Inc." son el mismo.
pub fn same_provider(a: Option<&str>, b: Option<&str>) -> bool {
    match (a.and_then(first_word), b.and_then(first_word)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn first_word(provider: &str) -> Option<String> {
    provider
        .split(|c: char| !c.is_alphanumeric())
        .find(|w| !w.is_empty())
        .map(str::to_lowercase)
}

fn is_microsoft(provider: Option<&str>) -> bool {
    same_provider(provider, Some("Microsoft"))
}

/// La mejor propuesta para cada dispositivo, juntando todas las fuentes. Los
/// dispositivos que reciben el mismo driver van en una sola propuesta. Las
/// excluidas también salen, marcadas.
pub fn proposals(
    devices: &[Device],
    offers: &[DriverOffer],
    exclusions: &Exclusions,
) -> Vec<Proposal> {
    type Key = (Verdict, usize, Option<ExclusionReason>, String);
    let mut grouped: BTreeMap<Key, Proposal> = BTreeMap::new();
    for device in devices {
        let mut matches: Vec<_> = offers
            .iter()
            .enumerate()
            .filter_map(|(index, offer)| judge(device, offer).map(|m| (m, index, offer)))
            .collect();
        // Si el mejor está excluido, que no tape a otro que sí se puede ofrecer.
        let allowed = |offer| exclusions.reason(device, offer).is_none();
        if matches.iter().any(|(_, _, offer)| allowed(offer)) {
            matches.retain(|(_, _, offer)| allowed(offer));
        }
        matches.sort_by(|(m1, _, o1), (m2, _, o2)| {
            m1.verdict
                .cmp(&m2.verdict)
                .then(m1.position.cmp(&m2.position))
                .then_with(|| o2.date.cmp(&o1.date))
                .then_with(|| by_version(o2, o1))
                .then(o1.source.cmp(&o2.source))
        });
        let Some(&(best, index, offer)) = matches.first() else {
            continue;
        };
        let Some(matched_id) = device_ids(device).nth(best.position) else {
            continue;
        };
        let mut sources: Vec<Source> = matches
            .iter()
            .filter(|(_, i, other)| *i == index || is_same_driver(offer, other))
            .map(|(_, _, other)| other.source)
            .collect();
        sources.sort_unstable();
        sources.dedup();

        let installed = device.driver.as_ref().and_then(|d| d.version.clone());
        let excluded = exclusions.reason(device, offer);
        grouped
            .entry((best.verdict, index, excluded, installed.unwrap_or_default()))
            .or_insert_with(|| Proposal {
                verdict: best.verdict,
                offer: offer.clone(),
                sources,
                matched_id: matched_id.clone(),
                exact: best.position < device.hardware_ids.len(),
                device_ids: Vec::new(),
                excluded,
            })
            .device_ids
            .push(device.instance_id.clone());
    }
    grouped.into_values().collect()
}

fn by_version(a: &DriverOffer, b: &DriverOffer) -> Ordering {
    a.version
        .as_deref()
        .zip(b.version.as_deref())
        .and_then(|(a, b)| compare_versions(a, b))
        .unwrap_or(Ordering::Equal)
}

fn is_same_driver(a: &DriverOffer, b: &DriverOffer) -> bool {
    a.version.is_some()
        && a.version == b.version
        && same_provider(a.provider.as_deref(), b.provider.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Category;

    const SUBSYS: &str = r"PCI\VEN_10EC&DEV_8126&SUBSYS_7E711462";
    const DEV: &str = r"PCI\VEN_10EC&DEV_8126";
    const CLASS: &str = r"PCI\CC_0200";

    fn device(provider: &str, version: &str, date: &str, matching: &str) -> Device {
        Device {
            instance_id: "dev".into(),
            name: "Red".into(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category: Category::Network,
            physical: true,
            hardware_ids: vec![SUBSYS.into(), DEV.into()],
            compatible_ids: vec![CLASS.into()],
            driver: Some(InstalledDriver {
                provider: Some(provider.into()),
                version: Some(version.into()),
                date: Some(date.into()),
                inf_name: None,
                matching_id: Some(matching.into()),
                rank: None,
            }),
            problem: None,
        }
    }

    fn offer(provider: &str, version: &str, date: &str, id: &str) -> DriverOffer {
        DriverOffer {
            source: Source::Catalog,
            update_id: format!("{provider}-{version}"),
            revision: 0,
            title: format!("{provider} Net Driver Update ({version})"),
            model: None,
            provider: Some(provider.into()),
            class: Some("Networking".into()),
            version: Some(version.into()),
            date: Some(date.into()),
            size: None,
            optional: false,
            hardware_ids: vec![id.to_lowercase()],
            device_ids: vec![],
        }
    }

    fn verdict(device: &Device, offer: &DriverOffer) -> Option<Verdict> {
        judge(device, offer).map(|m| m.verdict)
    }

    #[test]
    fn mas_nuevo_con_el_mismo_id_se_recomienda() {
        let d = device("Realtek", "1126.27.50.920", "2025-09-20", SUBSYS);
        let o = offer("Realtek", "1126.30.508.2026", "2026-05-08", SUBSYS);
        assert_eq!(verdict(&d, &o), Some(Verdict::Recommended));
    }

    #[test]
    fn un_driver_para_otra_placa_no_sirve() {
        // Caso real: el Catalog devuelve esta ficha al buscar DEV_8126.
        let d = device("Realtek", "1126.27.50.920", "2025-09-20", SUBSYS);
        let dell = r"PCI\VEN_10EC&DEV_8126&SUBSYS_0D0A1028&REV_05";
        let o = offer("Realtek", "1126.30.508.2026", "2026-05-08", dell);
        assert_eq!(judge(&d, &o), None);
    }

    #[test]
    fn mas_nuevo_pero_menos_especifico_pierde() {
        let d = device("Realtek", "1.0.0.0", "2020-01-01", SUBSYS);
        let o = offer("Realtek", "2.0.0.0", "2026-01-01", DEV);
        assert_eq!(judge(&d, &o), None);
    }

    #[test]
    fn mas_antiguo_nunca_se_recomienda() {
        let same_id = device("Realtek", "2.0.0.0", "2026-01-01", SUBSYS);
        let old = offer("Realtek", "1.0.0.0", "2020-01-01", SUBSYS);
        assert_eq!(judge(&same_id, &old), None);
        // Con un ID más específico se informa, sin recomendarlo.
        let generic = device("Microsoft", "10.0.26100.1", "2026-12-05", CLASS);
        assert_eq!(verdict(&generic, &old), Some(Verdict::OlderMoreSpecific));
    }

    #[test]
    fn fecha_mas_nueva_con_version_menor_no_se_recomienda() {
        // Caso real: dos familias de drivers de Realtek.
        let d = device("Realtek", "1126.27.50.920", "2025-09-20", SUBSYS);
        let o = offer("Realtek", "10.79.50.1003", "2025-10-03", SUBSYS);
        assert_eq!(judge(&d, &o), None);
    }

    #[test]
    fn misma_version_no_es_una_actualizacion() {
        let d = device("Realtek", "1.2.0.0", "2025-01-01", SUBSYS);
        let o = offer("Realtek", "1.2", "2026-01-01", SUBSYS);
        assert_eq!(judge(&d, &o), None);
    }

    #[test]
    fn microsoft_no_reemplaza_al_fabricante_pero_si_al_reves() {
        let oem = device("Realtek", "1.0.0.0", "2020-01-01", DEV);
        let generic = offer("Microsoft", "10.0.0.1", "2026-01-01", SUBSYS);
        assert_eq!(judge(&oem, &generic), None);

        let inbox = device("Microsoft", "10.0.26100.1", "2006-06-21", CLASS);
        let vendor = offer("Realtek", "1.0.0.0", "2021-08-03", DEV);
        assert_eq!(verdict(&inbox, &vendor), Some(Verdict::Recommended));
    }

    #[test]
    fn la_fecha_ficticia_de_intel_compara_por_version() {
        let d = device("INTEL", "10.1.1.45", INTEL_PLACEHOLDER, SUBSYS);
        let newer = offer("Intel Corporation", "10.1.2.0", INTEL_PLACEHOLDER, SUBSYS);
        assert_eq!(verdict(&d, &newer), Some(Verdict::Recommended));
        let older = offer("Intel", "10.1.1.9", "2024-01-01", SUBSYS);
        assert_eq!(judge(&d, &older), None);
    }

    #[test]
    fn proveedores_distintos_se_comparan_por_fecha() {
        let d = device("OEM", "9.0.0.0", "2020-01-01", SUBSYS);
        let o = offer("Realtek", "1.0.0.0", "2021-01-01", SUBSYS);
        assert_eq!(verdict(&d, &o), Some(Verdict::Recommended));
        assert!(same_provider(Some("MediaTek, Inc."), Some("Mediatek Inc.")));
        assert!(!same_provider(None, None));
    }

    #[test]
    fn sin_driver_instalado_vale_cualquiera_compatible() {
        let mut d = device("x", "1", "2020-01-01", SUBSYS);
        d.driver = None;
        let o = offer("Realtek", "1.0.0.0", "2001-01-01", DEV);
        assert_eq!(verdict(&d, &o), Some(Verdict::Recommended));
    }

    #[test]
    fn las_extensiones_quedan_fuera() {
        let d = device("Realtek", "1.0.0.0", "2020-01-01", SUBSYS);
        let mut o = offer("Realtek", "2.0.0.0", "2026-01-01", SUBSYS);
        o.title = "Realtek Extension Driver Update (2.0.0.0)".into();
        assert_eq!(judge(&d, &o), None);
    }

    #[test]
    fn lo_excluido_sale_marcado_y_no_tapa_a_otro() {
        let d = device("Realtek", "1.0.0.0", "2020-01-01", SUBSYS);
        let mut firmware = offer("Realtek", "3.0.0.0", "2026-01-01", SUBSYS);
        firmware.title = "Realtek - Firmware - 3.0.0.0".into();
        let normal = offer("Realtek", "2.0.0.0", "2025-01-01", SUBSYS);
        let find = |offers: &[DriverOffer], exclusions: &Exclusions| {
            let result = proposals(std::slice::from_ref(&d), offers, exclusions);
            assert_eq!(result.len(), 1);
            (result[0].offer.version.clone(), result[0].excluded)
        };
        let initial = Exclusions::default();
        assert_eq!(
            find(std::slice::from_ref(&firmware), &initial),
            (Some("3.0.0.0".into()), Some(ExclusionReason::Firmware))
        );
        let both = [firmware, normal];
        assert_eq!(find(&both, &initial), (Some("2.0.0.0".into()), None));
        let allowed = Exclusions {
            firmware: false,
            ..initial
        };
        assert_eq!(find(&both, &allowed), (Some("3.0.0.0".into()), None));
    }

    #[test]
    fn versiones_por_numero_y_no_por_texto() {
        assert_eq!(compare_versions("1.10.0", "1.9"), Some(Ordering::Greater));
        assert_eq!(compare_versions("1.2", "1.2.0.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("n/a", "1.2"), None);
    }

    #[test]
    fn junta_fuentes_y_dispositivos_iguales() {
        let a = device("Realtek", "1.0.0.0", "2020-01-01", SUBSYS);
        let mut b = a.clone();
        b.instance_id = "dev2".into();
        let catalog = offer("Realtek", "2.0.0.0", "2026-01-01", SUBSYS);
        let mut wu = catalog.clone();
        wu.source = Source::WindowsUpdate;
        let older = offer("Realtek", "1.5.0.0", "2025-01-01", SUBSYS);

        let result = proposals(&[a, b], &[older, catalog, wu], &Exclusions::default());
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].offer.source, Source::WindowsUpdate);
        assert_eq!(result[0].sources, [Source::WindowsUpdate, Source::Catalog]);
        assert_eq!(result[0].device_ids, ["dev", "dev2"]);
        assert!(result[0].exact);
    }

    #[test]
    fn gana_el_id_mas_especifico_aunque_sea_menos_nuevo() {
        let d = device("Realtek", "1.0.0.0", "2020-01-01", CLASS);
        let general = offer("Realtek", "3.0.0.0", "2026-01-01", DEV);
        let specific = offer("Realtek", "2.0.0.0", "2025-01-01", SUBSYS);
        let result = proposals(&[d], &[general, specific], &Exclusions::default());
        assert_eq!(result[0].offer.version.as_deref(), Some("2.0.0.0"));
    }
}
