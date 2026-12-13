//! Drivers del Microsoft Update Catalog. No depende del servicio de Windows
//! Update. Busca y descarga; de instalar se ocupa `installer`.

mod client;
mod download;
mod ids;
mod parser;
mod products;

use std::collections::HashMap;
use std::time::Duration;

use futures_util::{StreamExt, stream};

pub use client::Client;
pub(crate) use download::is_update_id;
use ids::Plan;
use parser::{Details, Page, Row};

use crate::error::Result;
use crate::model::{CatalogResult, Device, DriverOffer, Source, Verdict};
use crate::{date, matching, wu_service};

/// Fichas que se abren por cada página de resultados antes de rendirse.
const MAX_DETAILS: usize = 10;
/// Dispositivos a la vez; las peticiones las limita además `Client`.
const DEVICES_AT_ONCE: usize = 6;
/// Cada cuánto se informa mientras dura una pausa.
const PAUSE_REPORT: Duration = Duration::from_secs(5);

/// Cómo va la búsqueda. Puede tardar minutos: los resultados se entregan
/// según llegan.
pub struct Progress<'a> {
    pub done: usize,
    pub total: usize,
    pub offer: Option<&'a DriverOffer>,
    /// Microsoft pidió esperar: cuánto falta para seguir.
    pub pause_left: Option<Duration>,
}

/// Busca drivers para cada dispositivo. Que falle uno no detiene a los demás;
/// solo es un error si fallan todos.
pub async fn search(
    client: &Client,
    devices: &[Device],
    progress: impl Fn(Progress),
) -> Result<CatalogResult> {
    let build = wu_service::windows_build()?;
    let targets = targets(devices);
    let total = targets.len();
    let report = |done, offer: Option<&DriverOffer>| {
        progress(Progress {
            done,
            total,
            offer,
            pause_left: client.pause_left(),
        });
    };
    report(0, None);

    let mut summary = CatalogResult {
        searched: total,
        ..CatalogResult::default()
    };
    let mut last_error = None;
    let mut done = 0;
    // En una lista y no dentro del `stream`: si no, el compilador no puede
    // probar que esta función se pueda mover entre hilos.
    let searches: Vec<_> = targets
        .iter()
        .map(|(device, plan)| search_device(client, device, plan, build))
        .collect();
    let mut results = stream::iter(searches).buffer_unordered(DEVICES_AT_ONCE);
    let mut paused = false;
    loop {
        let result = match tokio::time::timeout(PAUSE_REPORT, results.next()).await {
            Ok(Some(result)) => result,
            Ok(None) => break,
            // Nada nuevo en un rato: avisar si es por una pausa, o si terminó.
            Err(_) => {
                let pausing = client.pause_left().is_some();
                if pausing || paused {
                    report(done, None);
                }
                paused = pausing;
                continue;
            }
        };
        done += 1;
        match result {
            Ok(found) => {
                summary.truncated += usize::from(found.truncated);
                report(done, found.offer.as_ref());
                summary.offers.extend(found.offer);
            }
            Err(e) => {
                tracing::warn!("consulta al Catalog fallida: {e}");
                summary.failed += 1;
                last_error = Some(e);
                report(done, None);
            }
        }
    }
    client.save();
    if let Some(e) = last_error
        && summary.failed == total
    {
        return Err(e);
    }

    summary.offers.sort_by(|a, b| a.update_id.cmp(&b.update_id));
    summary.offers.dedup_by(|a, b| a.update_id == b.update_id);
    for offer in &mut summary.offers {
        offer.device_ids = devices
            .iter()
            .filter(|d| matching::judge(d, offer).is_some())
            .map(|d| d.instance_id.clone())
            .collect();
    }
    tracing::info!(
        searched = total,
        failed = summary.failed,
        truncated = summary.truncated,
        offers = summary.offers.len(),
        "búsqueda en el Catalog terminada"
    );
    Ok(summary)
}

/// Los dispositivos con los mismos IDs y el mismo driver se buscan una vez.
/// Primero los que tienen un problema o un driver del fabricante, que son los
/// que más a menudo tienen novedades.
fn targets(devices: &[Device]) -> Vec<(&Device, Plan)> {
    let mut unique = HashMap::new();
    for device in devices {
        if let Some(plan) = ids::plan(device) {
            let version = device.driver.as_ref().map(|d| &d.version);
            unique
                .entry((&device.hardware_ids, version))
                .or_insert((device, plan));
        }
    }
    let mut targets: Vec<(&Device, Plan)> = unique.into_values().collect();
    targets.sort_by_key(|(device, _)| {
        let provider = device.driver.as_ref().and_then(|d| d.provider.as_deref());
        let likely =
            device.problem.is_some() || !matching::same_provider(provider, Some("Microsoft"));
        (!likely, &device.name, &device.instance_id)
    });
    targets
}

#[derive(Default)]
struct Found {
    offer: Option<DriverOffer>,
    truncated: bool,
}

async fn search_device(client: &Client, device: &Device, plan: &Plan, build: u32) -> Result<Found> {
    let mut pages = Vec::new();
    for gate in &plan.gates {
        pages.push(client.search(gate).await?);
    }
    // Primero lo de esta placa, si lo general no cabe en una página y puede
    // tener algo que interese.
    let incomplete = pages
        .iter()
        .any(|p| p.more && may_have_news(device, p, build, plan.better_id));
    if incomplete && let Some(board) = &plan.board {
        pages.insert(0, client.search(board).await?);
    }

    let mut found = Found::default();
    for page in &pages {
        let scan = scan_page(client, device, page, build, plan.better_id).await?;
        match scan.offer {
            Some((offer, Verdict::Recommended)) => {
                return Ok(Found {
                    offer: Some(offer),
                    truncated: false,
                });
            }
            // Se guarda, pero puede haber uno mejor en otra página.
            Some((offer, Verdict::OlderMoreSpecific)) => {
                found.offer.get_or_insert(offer);
            }
            None => found.truncated |= !scan.finished,
        }
    }
    if found.truncated {
        tracing::info!(device = device.name, "quedaron fichas sin revisar");
    }
    Ok(found)
}

/// `false` si ya la primera ficha que se puede usar es demasiado antigua.
fn may_have_news(device: &Device, page: &Page, build: u32, better_id: bool) -> bool {
    let first = page
        .rows
        .iter()
        .map(|row| worth_opening(device, row, build, better_id))
        .find(|worth| *worth != Worth::Skip);
    first != Some(Worth::Stop)
}

struct Scan {
    offer: Option<(DriverOffer, Verdict)>,
    /// No queda nada por mirar que pudiera servir.
    finished: bool,
}

/// Abre las fichas de una página, de la más nueva a la más antigua, hasta dar
/// con una que sirva.
async fn scan_page(
    client: &Client,
    device: &Device,
    page: &Page,
    build: u32,
    better_id: bool,
) -> Result<Scan> {
    let mut opened = 0;
    for row in &page.rows {
        match worth_opening(device, row, build, better_id) {
            Worth::Open if opened == MAX_DETAILS => {
                return Ok(Scan {
                    offer: None,
                    finished: false,
                });
            }
            Worth::Open => opened += 1,
            Worth::Skip => continue,
            Worth::Stop => {
                return Ok(Scan {
                    offer: None,
                    finished: true,
                });
            }
        }
        let details = client.details(&row.update_id).await?;
        if let Some(offer) = to_offer(row, &details)
            && let Some(m) = matching::judge(device, &offer)
        {
            return Ok(Scan {
                offer: Some((offer, m.verdict)),
                finished: true,
            });
        }
    }
    Ok(Scan {
        offer: None,
        finished: !page.more,
    })
}

#[derive(Debug, PartialEq, Eq)]
enum Worth {
    Open,
    Skip,
    /// Ni esta ni las siguientes, que son más antiguas.
    Stop,
}

/// Descarta lo que ya se sabe con la lista, sin abrir la ficha. `better_id`:
/// el dispositivo tiene IDs más específicos que el del driver actual, y
/// entonces interesa aunque sea más antiguo.
fn worth_opening(device: &Device, row: &Row, build: u32, better_id: bool) -> Worth {
    let installed = device.driver.as_ref();
    let days = |iso: Option<&String>| iso.and_then(|d| date::days_from_iso(d));
    let row_days = days(row.date.as_ref());
    let installed_days = days(installed.and_then(|d| d.date.as_ref()));
    // La lista va un día por detrás de la ficha.
    if let (Some(row), Some(installed)) = (row_days, installed_days)
        && row + 1 < installed
        && !better_id
    {
        return Worth::Stop;
    }
    if !products::applies_to(&row.products, build) {
        return Worth::Skip;
    }
    // El título empieza por el proveedor.
    let not_newer = installed.is_some_and(|d| {
        matching::same_provider(d.provider.as_deref(), Some(&row.title))
            && row
                .version
                .as_deref()
                .zip(d.version.as_deref())
                .and_then(|(new, old)| matching::compare_versions(new, old))
                .is_some_and(|o| o.is_le())
    });
    if not_newer && !better_id {
        return Worth::Skip;
    }
    Worth::Open
}

/// `None` si no es para x64.
fn to_offer(row: &Row, details: &Details) -> Option<DriverOffer> {
    let x64 = details.architectures.to_ascii_uppercase().contains("AMD64");
    x64.then(|| DriverOffer {
        source: Source::Catalog,
        update_id: row.update_id.clone(),
        revision: 0,
        title: row.title.clone(),
        model: details.model.clone(),
        provider: details.provider.clone(),
        class: details.class.clone(),
        version: details.version.clone().or_else(|| row.version.clone()),
        date: details.date.clone().or_else(|| row.date.clone()),
        size: row.size,
        optional: false,
        hardware_ids: details.hardware_ids.clone(),
        device_ids: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, InstalledDriver};

    fn device() -> Device {
        Device {
            instance_id: "a".into(),
            name: "Red".into(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category: Category::Network,
            physical: true,
            hardware_ids: vec![r"PCI\VEN_10EC&DEV_8126".into()],
            compatible_ids: vec![],
            driver: Some(InstalledDriver {
                provider: Some("Realtek".into()),
                version: Some("1126.27.50.920".into()),
                date: Some("2025-09-20".into()),
                inf_name: None,
                matching_id: Some(r"PCI\VEN_10EC&DEV_8126".into()),
                rank: None,
            }),
            problem: None,
        }
    }

    fn row(date: &str, version: &str) -> Row {
        Row {
            update_id: String::new(),
            title: "Realtek Net Driver Update".into(),
            products: "Windows 11 Client, version 25H2 and later, Servicing Drivers".into(),
            date: Some(date.into()),
            version: Some(version.into()),
            size: None,
        }
    }

    #[test]
    fn solo_abre_las_fichas_que_pueden_servir() {
        let worth = |row: &Row, build, better| worth_opening(&device(), row, build, better);
        let newer = row("2026-05-07", "1126.30.508.2026");
        assert_eq!(worth(&newer, 26_300, false), Worth::Open);
        assert_eq!(worth(&newer, 22_631, false), Worth::Skip);
        let other_family = row("2025-10-02", "10.79.50.1003");
        assert_eq!(worth(&other_family, 26_300, false), Worth::Skip);
        let old = row("2025-01-01", "1.0.0.0");
        assert_eq!(worth(&old, 26_300, false), Worth::Stop);
        assert_eq!(worth(&old, 26_300, true), Worth::Open);
        // Un día de diferencia puede ser el desfase de la lista.
        let same_day = row("2025-09-19", "1126.28.0.0");
        assert_eq!(worth(&same_day, 26_300, false), Worth::Open);
    }

    #[test]
    fn los_dispositivos_iguales_se_buscan_una_vez() {
        let mut twin = device();
        twin.instance_id = "b".into();
        assert_eq!(targets(&[device(), twin]).len(), 1);
    }
}
