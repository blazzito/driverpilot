//! Instala los drivers que eligió el usuario, y solo esos.
//!
//! Orden: descargar y comprobar todo, punto de restauración, respaldo de los
//! drivers actuales, e instalar uno a uno. Si algo falla antes de instalar, el
//! sistema queda como estaba.

pub mod history;
mod package;
pub mod revert;
mod setup;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
pub use tokio::sync::watch;

use crate::error::{Error, Result};
use crate::model::{Device, DriverOffer, Source, Verdict, WuState};
use crate::safety::exclusions::Exclusions;
use crate::safety::{self, Turn, backup, restore};
use crate::sources::{catalog, windows_update};
use crate::{date, devices, matching, wu_service};
use history::{Change, DriverVersion, Entry, Log, State};
pub use package::Ready;
use package::{Choice, Limit};

/// Una actualización elegida.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub offer: DriverOffer,
    pub device_ids: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub restore_point: bool,
    /// Descripción del punto, en el idioma de la interfaz.
    pub restore_point_name: String,
    /// El usuario aceptó activar Windows Update mientras haga falta.
    pub enable_windows_update: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Downloading,
    Verifying,
    /// No se instalará; el motivo va en el informe.
    Discarded,
    RestorePoint,
    Backup,
    Installing,
    Reverting,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: Stage,
    /// A qué actualización se refiere; `None` si es de todas.
    pub update_id: Option<String>,
    pub done: u64,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub code: &'static str,
    pub detail: String,
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self {
            code: e.code(),
            detail: e.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemResult {
    pub update_id: String,
    /// `None` si se instaló.
    pub error: Option<Failure>,
    pub reboot: bool,
    /// Aviso nuevo del dispositivo tras instalar (código `CM_PROB_*`).
    pub problem: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub items: Vec<ItemResult>,
    pub restore_point: Option<u32>,
    pub backup_id: Option<String>,
    pub reboot: bool,
    /// Windows Update no se pudo volver a deshabilitar.
    pub service_error: Option<Failure>,
}

/// Cuánto se espera a que un dispositivo vuelva tras cambiarle el driver.
const SETTLE: u32 = 15;

/// Lo máximo que puede tardar en comprobarse un paquete, que suele ser cosa de
/// segundos. Pasado este tiempo se salta y se sigue con los demás.
const VERIFY_LIMIT: Duration = Duration::from_secs(3 * 60);

/// Lo que el usuario pide dejar mientras se descarga y se comprueba.
#[derive(Debug, Clone, Default)]
pub struct Stop {
    pub all: bool,
    /// `update_id` de las que se saltan.
    pub skip: HashSet<String>,
}

impl Stop {
    fn reason(&self, update_id: &str) -> Option<Error> {
        if self.all {
            Some(Error::Cancelled)
        } else if self.skip.contains(update_id) {
            Some(Error::Skipped)
        } else {
            None
        }
    }
}

/// Lo comprobado de cada actualización, listo para instalar.
struct Prepared {
    item: Item,
    /// El paquete extraído. `None` si es de Windows Update, que descarga y
    /// comprueba por su cuenta.
    package: Option<PathBuf>,
    infs: Vec<Ready>,
}

/// Lo que no cambia durante toda la operación.
struct Plan {
    options: Options,
    exclusions: Exclusions,
    /// Los dispositivos marcados, de todas las actualizaciones.
    selected: HashSet<String>,
    downloads: PathBuf,
}

impl Plan {
    /// Comprueba con la lista actual de dispositivos qué cambiaría: entre la
    /// descarga y la instalación pudo conectarse o actualizarse alguno.
    fn inspect(&self, ready: &mut Prepared, present: &[Device], limit: &Limit) -> Result<()> {
        self.targets(&ready.item, present)?;
        if let Some(package) = &ready.package {
            let choice = Choice {
                offer: &ready.item.offer,
                device_ids: &ready.item.device_ids,
                selected: &self.selected,
                exclusions: &self.exclusions,
            };
            ready.infs = package::inspect(package, present, &choice, limit)?;
        }
        Ok(())
    }

    /// Primera criba, solo con la ficha: alguno de los elegidos sigue
    /// mereciendo la actualización y no llegaría a otros.
    fn targets(&self, item: &Item, present: &[Device]) -> Result<()> {
        let mut useful = false;
        for device in present {
            let Some(found) = matching::judge(device, &item.offer) else {
                continue;
            };
            if self.exclusions.reason(device, &item.offer).is_some() {
                return Err(Error::SharedWithExcluded);
            }
            if found.verdict == Verdict::Recommended
                && item.device_ids.contains(&device.instance_id)
            {
                useful = true;
            } else if item.offer.source == Source::WindowsUpdate
                && !self.selected.contains(&device.instance_id)
            {
                // Con los del Catalog lo dirá el paquete, que es más exacto.
                return Err(Error::AffectsOthers(device.name.clone()));
            }
        }
        if useful {
            Ok(())
        } else {
            Err(Error::NotApplicable)
        }
    }
}

type OnProgress = Arc<dyn Fn(Progress) + Send + Sync>;

/// Solo es un error si no se llegó a instalar nada; lo de cada actualización
/// va en el informe. `stop` solo cuenta hasta que se empieza a cambiar el
/// sistema.
pub async fn run(
    client: &catalog::Client,
    items: Vec<Item>,
    options: Options,
    exclusions: Exclusions,
    mut stop: watch::Receiver<Stop>,
    progress: impl Fn(Progress) + Send + Sync + 'static,
) -> Result<Report> {
    let progress: OnProgress = Arc::new(progress);
    let turn = blocking(safety::begin).await?;
    let plan = Arc::new(Plan {
        options,
        exclusions,
        selected: selected(&items),
        downloads: turn.root.join("downloads"),
    });
    // Restos de un cierre inesperado: no se reutiliza nada.
    remove(&plan.downloads);

    let present = Arc::new(blocking(devices::list_present).await?);
    let mut prepared = Vec::new();
    let mut failed = Vec::new();
    for item in items {
        let id = item.offer.update_id.clone();
        match prepare(client, item, &present, &plan, &mut stop, &progress).await {
            Ok(ready) => prepared.push(ready),
            Err(Error::Cancelled) => break,
            Err(e) => {
                progress(Progress {
                    stage: Stage::Discarded,
                    update_id: Some(id.clone()),
                    done: 0,
                    total: None,
                });
                failed.push(failure(id, e));
            }
        }
    }
    let stop = stop.borrow().clone();
    let cancelled = stop.all;
    // Pudo pedirse justo cuando terminaba de comprobarse.
    prepared.retain(|ready| {
        let id = &ready.item.offer.update_id;
        let reason = stop.reason(id);
        let keep = reason.is_none();
        failed.extend(reason.map(|e| failure(id.clone(), e)));
        keep
    });
    blocking(move || {
        let result = if cancelled {
            Err(Error::Cancelled)
        } else {
            change(&turn, prepared, failed, &plan, &progress)
        };
        // Antes de ceder el turno: otra operación podría usar la carpeta.
        remove(&plan.downloads);
        drop(turn);
        result
    })
    .await
}

/// Descarga y comprueba actualizaciones en `dir`, sin instalar nada. Devuelve
/// los `.inf` que se instalarían. Para diagnóstico: no pide administrador.
pub async fn check(
    client: &catalog::Client,
    items: Vec<Item>,
    dir: &Path,
) -> Result<Vec<(String, Result<Vec<Ready>>)>> {
    let silent: OnProgress = Arc::new(|_| {});
    let (_sender, mut stop) = watch::channel(Stop::default());
    let plan = Arc::new(Plan {
        options: Options {
            restore_point: false,
            restore_point_name: String::new(),
            enable_windows_update: false,
        },
        exclusions: Exclusions::default(),
        selected: selected(&items),
        downloads: dir.to_owned(),
    });
    let present = Arc::new(blocking(devices::list_present).await?);
    let mut results = Vec::new();
    for item in items {
        let title = item.offer.title.clone();
        let ready = prepare(client, item, &present, &plan, &mut stop, &silent).await;
        results.push((title, ready.map(|r| r.infs)));
    }
    Ok(results)
}

fn selected(items: &[Item]) -> HashSet<String> {
    items.iter().flat_map(|i| i.device_ids.clone()).collect()
}

fn failure(update_id: String, e: Error) -> ItemResult {
    tracing::error!(update_id, "no se pudo actualizar: {e}");
    ItemResult {
        update_id,
        error: Some(e.into()),
        reboot: false,
        problem: None,
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Interrupted)?
}

fn remove(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!("no se pudo borrar {}: {e}", dir.display());
        }
        _ => {}
    }
}

async fn prepare(
    client: &catalog::Client,
    item: Item,
    present: &Arc<Vec<Device>>,
    plan: &Arc<Plan>,
    stop: &mut watch::Receiver<Stop>,
    progress: &OnProgress,
) -> Result<Prepared> {
    if let Some(reason) = stop.borrow().reason(&item.offer.update_id) {
        return Err(reason);
    }
    plan.targets(&item, present)?;
    let mut ready = Prepared {
        item,
        package: None,
        infs: Vec::new(),
    };
    let offer = &ready.item.offer;
    if offer.source == Source::WindowsUpdate {
        let disabled = wu_service::status()?.state == WuState::Disabled;
        return if disabled && !plan.options.enable_windows_update {
            Err(Error::WuDisabled)
        } else {
            Ok(ready)
        };
    }
    let step = |stage, done, total| {
        progress(Progress {
            stage,
            update_id: Some(offer.update_id.clone()),
            done,
            total,
        });
    };
    step(Stage::Downloading, 0, offer.size);
    let on_bytes = |done, total: Option<u64>| {
        step(Stage::Downloading, done, total.or(offer.size));
    };
    let cabs = tokio::select! {
        cabs = client.download(&offer.update_id, &plan.downloads, &on_bytes) => cabs?,
        reason = stopped(stop, &offer.update_id) => return Err(reason),
    };
    step(Stage::Verifying, 0, None);
    tracing::info!(title = offer.title, "comprobando el paquete");
    let id = offer.update_id.clone();
    let package = plan.downloads.join(&id);
    let limit = Arc::new(Limit::new(VERIFY_LIMIT));
    let inner = Arc::clone(&limit);
    let (plan, present) = (Arc::clone(plan), Arc::clone(present));
    let work = blocking(move || {
        for cab in &cabs {
            // Cada uno en su carpeta: pueden repetir nombres de archivo.
            package::extract(cab, &cab.with_extension(""), &inner)?;
        }
        ready.package = Some(package);
        plan.inspect(&mut ready, &present, &inner)?;
        Ok(ready)
    });
    // Si Windows no responde, su hilo se queda solo: lo que hacía era leer.
    let reason = tokio::select! {
        ready = work => return ready,
        reason = stopped(stop, &id) => reason,
        () = tokio::time::sleep(VERIFY_LIMIT) => Error::TimedOut,
    };
    limit.stop();
    Err(reason)
}

/// Termina cuando se cancela o se salta; si ya nadie puede pedirlo, nunca.
async fn stopped(stop: &mut watch::Receiver<Stop>, update_id: &str) -> Error {
    loop {
        if let Some(reason) = stop.borrow_and_update().reason(update_id) {
            return reason;
        }
        if stop.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// A partir de aquí se cambia el sistema.
fn change(
    turn: &Turn,
    prepared: Vec<Prepared>,
    mut items: Vec<ItemResult>,
    plan: &Plan,
    progress: &OnProgress,
) -> Result<Report> {
    let step = |stage, update_id: Option<&str>, done, total| {
        progress(Progress {
            stage,
            update_id: update_id.map(str::to_owned),
            done,
            total,
        });
    };
    let mut present = devices::list_present()?;
    let mut valid = Vec::new();
    for mut ready in prepared {
        match plan.inspect(&mut ready, &present, &Limit::new(VERIFY_LIMIT)) {
            Ok(()) => valid.push(ready),
            Err(e) => {
                let id = ready.item.offer.update_id;
                step(Stage::Discarded, Some(&id), 0, None);
                items.push(failure(id, e));
            }
        }
    }
    if valid.is_empty() {
        return Ok(Report {
            items,
            restore_point: None,
            backup_id: None,
            reboot: false,
            service_error: None,
        });
    }
    // Windows Update al final: así su servicio pasa menos tiempo activado.
    valid.sort_by_key(|p| p.item.offer.source == Source::WindowsUpdate);
    let mut log = Log::open(&turn.root)?;

    let restore_point = if plan.options.restore_point {
        step(Stage::RestorePoint, None, 0, None);
        Some(restore::create_in(turn, &plan.options.restore_point_name)?.sequence)
    } else {
        None
    };
    let backup_id = back_up(turn, &valid, &present, |done, total| {
        step(Stage::Backup, None, done as u64, Some(total as u64));
    })?;

    let mut service = None;
    let mut service_failure: Option<Failure> = None;
    for mut ready in valid {
        let offer = ready.item.offer.clone();
        step(Stage::Installing, Some(&offer.update_id), 0, None);
        if offer.source == Source::WindowsUpdate
            && plan.options.enable_windows_update
            && service.is_none()
            && service_failure.is_none()
        {
            match wu_service::enable_temporarily(turn) {
                Ok(enabled) => service = enabled,
                Err(e) => service_failure = Some(e.into()),
            }
        }
        if offer.source == Source::WindowsUpdate
            && let Some(reason) = &service_failure
        {
            items.push(ItemResult {
                update_id: offer.update_id,
                error: Some(reason.clone()),
                reboot: false,
                problem: None,
            });
            continue;
        }
        // Las anteriores pudieron cambiar lo que haría esta.
        if let Err(e) = plan.inspect(&mut ready, &present, &Limit::new(VERIFY_LIMIT)) {
            items.push(failure(offer.update_id, e));
            continue;
        }
        let entry = Entry {
            date: date::now_utc(),
            source: offer.source,
            update_id: offer.update_id.clone(),
            title: offer.title,
            state: State::Started,
            reboot: false,
            signer: ready.infs.first().map(|i| i.signer.clone()),
            backup_id: backup_id.clone(),
            restore_point,
            changes: Vec::new(),
            reverted: None,
        };
        // Si no se puede anotar, tampoco se instala: no habría cómo revertir.
        items.push(match log.start(entry) {
            Ok(()) => install_one(&ready, &mut present, &mut log),
            Err(e) => failure(offer.update_id, e),
        });
    }
    let service_error = service.and_then(|s| s.restore().err()).map(Into::into);
    let reboot = items.iter().any(|i| i.reboot);
    tracing::info!(
        instalados = items.iter().filter(|i| i.error.is_none()).count(),
        fallidos = items.iter().filter(|i| i.error.is_some()).count(),
        reboot,
        "actualización terminada"
    );
    Ok(Report {
        items,
        restore_point,
        backup_id,
        reboot,
        service_error,
    })
}

/// Respalda los drivers de todo lo que puede cambiar.
fn back_up(
    turn: &Turn,
    valid: &[Prepared],
    present: &[Device],
    progress: impl Fn(usize, usize),
) -> Result<Option<String>> {
    let affected: Vec<Device> = present
        .iter()
        .filter(|d| {
            valid.iter().any(|p| {
                p.item.device_ids.contains(&d.instance_id)
                    || p.infs.iter().any(|i| i.targets.contains(&d.instance_id))
                    || matching::judge(d, &p.item.offer).is_some()
            })
        })
        .cloned()
        .collect();
    match backup::create_in(turn, &affected, progress) {
        Ok(saved) if saved.failed.is_empty() => Ok(Some(saved.id)),
        // Sin respaldo no se podría volver atrás.
        Ok(_) => Err(Error::IncompleteBackup),
        // Los drivers que vienen con Windows siguen en el sistema.
        Err(Error::NothingToBackUp) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `present` es cómo está todo justo antes, y queda como está después. Lo que
/// falle a partir de la instalación no oculta lo que ya se hizo.
fn install_one(ready: &Prepared, present: &mut Vec<Device>, log: &mut Log) -> ItemResult {
    let offer = &ready.item.offer;
    let mut reboot = false;
    let mut error = None;
    if offer.source == Source::WindowsUpdate {
        match windows_update::install(&offer.update_id, offer.revision) {
            Ok(needed) => reboot = needed,
            Err(e) => error = Some(e),
        }
    }
    for inf in &ready.infs {
        tracing::info!(inf = %inf.inf.display(), firma = inf.signer, "instalando");
        match setup::install(&inf.inf) {
            Ok(needed) => reboot |= needed,
            Err(e) => {
                tracing::error!(inf = %inf.inf.display(), "{e}");
                error.get_or_insert(e);
            }
        }
    }

    let wanted: Vec<&String> = present
        .iter()
        .map(|d| &d.instance_id)
        .filter(|id| ready.item.device_ids.contains(id))
        .collect();
    let after = settled(&wanted, error.is_none() && !reboot);
    let outcome = match &after {
        Some(after) => compare(&ready.item.device_ids, present, after),
        None => Outcome::default(),
    };
    // Windows puede decir que sí y dejar el de antes: manda lo que tienen los
    // dispositivos elegidos. Si no se pudo mirar, se cree a Windows.
    if matches!(error, None | Some(Error::NotApplied)) {
        let unknown = after.is_none() || outcome.missing;
        error = (!outcome.applied && !reboot && !(unknown && error.is_none()))
            .then_some(Error::NotApplied);
    }
    // Un dispositivo que no vuelve suele necesitarlo.
    reboot |= outcome.missing && error.is_none();

    let noted = log.finish(|entry| {
        entry.state = if error.is_none() {
            State::Installed
        } else {
            State::Failed
        };
        entry.reboot = reboot;
        entry.changes = outcome.changes;
    });
    // El cambio ya está hecho: el resultado es el de la instalación.
    if let Err(e) = noted {
        tracing::error!("{e}");
    }
    if let Some(after) = after {
        *present = after;
    }
    let id = offer.update_id.clone();
    ItemResult {
        reboot,
        problem: outcome.problem,
        ..match error {
            Some(e) => failure(id, e),
            None => ItemResult {
                update_id: id,
                error: None,
                reboot,
                problem: None,
            },
        }
    }
}

/// La lista de dispositivos después de instalar. Al cambiar de driver, un
/// dispositivo desaparece un momento: con `wait` se espera a que vuelva.
fn settled(wanted: &[&String], wait: bool) -> Option<Vec<Device>> {
    let mut left = if wait { SETTLE } else { 0 };
    loop {
        let after = devices::list_present()
            .inspect_err(|e| tracing::error!("tras instalar: {e}"))
            .ok();
        let complete = after.as_ref().is_some_and(|after| {
            wanted
                .iter()
                .all(|id| after.iter().any(|d| d.instance_id == **id))
        });
        if complete || left == 0 {
            return after;
        }
        left -= 1;
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[derive(Debug, Default)]
struct Outcome {
    /// En cualquier dispositivo, también los que no se esperaban.
    changes: Vec<Change>,
    /// Cambió el driver de alguno de los elegidos.
    applied: bool,
    /// Alguno de los elegidos ya no está.
    missing: bool,
    /// Aviso nuevo en uno de los que cambiaron.
    problem: Option<u32>,
}

fn compare(chosen_ids: &[String], before: &[Device], after: &[Device]) -> Outcome {
    let mut outcome = Outcome::default();
    for old in before {
        let chosen = chosen_ids.contains(&old.instance_id);
        let Some(new) = after.iter().find(|d| d.instance_id == old.instance_id) else {
            outcome.missing |= chosen;
            continue;
        };
        let (was, is) = (describe(old), describe(new));
        if was == is {
            continue;
        }
        outcome.applied |= chosen;
        if new.problem != old.problem {
            outcome.problem = outcome.problem.or(new.problem);
        }
        outcome.changes.push(Change {
            instance_id: old.instance_id.clone(),
            name: old.name.clone(),
            before: was,
            after: is,
        });
    }
    outcome
}

fn describe(device: &Device) -> Option<DriverVersion> {
    device.driver.as_ref().map(|d| DriverVersion {
        provider: d.provider.clone(),
        version: d.version.clone(),
        date: d.date.clone(),
        inf_name: d.inf_name.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, InstalledDriver};
    use crate::safety::exclusions::ExcludedDevice;

    const ID: &str = r"ACPI\AMDI0030";

    pub fn device(instance_id: &str, extra_id: &str, version: &str) -> Device {
        Device {
            instance_id: instance_id.into(),
            name: "AMD GPIO Controller".into(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category: Category::Chipset,
            physical: true,
            hardware_ids: vec![extra_id.into(), ID.into()],
            compatible_ids: vec![],
            driver: Some(InstalledDriver {
                provider: Some("AMD".into()),
                version: Some(version.into()),
                date: Some("2025-11-10".into()),
                inf_name: Some("oem1.inf".into()),
                matching_id: Some(ID.into()),
                rank: None,
            }),
            problem: None,
        }
    }

    pub fn item(device_ids: &[&str]) -> Item {
        Item {
            offer: DriverOffer {
                source: Source::Catalog,
                update_id: "1".into(),
                revision: 0,
                title: "AMD System Driver Update".into(),
                model: None,
                provider: Some("AMD".into()),
                class: None,
                version: Some("2.2.0.137".into()),
                date: Some("2026-03-22".into()),
                size: None,
                optional: false,
                hardware_ids: vec![ID.into()],
                device_ids: vec![],
            },
            device_ids: device_ids.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn plan(selected: &[&str], exclusions: Exclusions) -> Plan {
        Plan {
            options: Options {
                restore_point: false,
                restore_point_name: String::new(),
                enable_windows_update: false,
            },
            exclusions,
            selected: selected.iter().map(|s| (*s).to_owned()).collect(),
            downloads: PathBuf::new(),
        }
    }

    #[tokio::test]
    async fn saltar_una_no_detiene_a_las_demas() {
        let (sender, mut stop) = watch::channel(Stop::default());
        sender.send_modify(|s| s.skip.extend(["1".to_owned()]));
        assert!(matches!(stopped(&mut stop, "1").await, Error::Skipped));
        assert!(stop.borrow().reason("2").is_none());
        let waiting = tokio::time::timeout(Duration::from_millis(50), stopped(&mut stop, "2"));
        assert!(waiting.await.is_err());
        sender.send_modify(|s| s.all = true);
        assert!(matches!(stopped(&mut stop, "2").await, Error::Cancelled));
    }

    #[test]
    fn solo_si_alguno_de_los_elegidos_sigue_mejorando() {
        let present = [device("a", "x", "2.2.0.136"), device("c", "z", "2.2.0.137")];
        let plan = plan(&["a", "c"], Exclusions::default());
        assert!(plan.targets(&item(&["a", "c"]), &present).is_ok());
        // Ya actualizado, o desconectado.
        assert!(matches!(
            plan.targets(&item(&["c", "otro"]), &present),
            Err(Error::NotApplicable)
        ));
    }

    #[test]
    fn no_instala_si_alcanzaria_a_otro_dispositivo() {
        let present = [device("a", "x", "2.2.0.136"), device("b", "y", "2.2.0.136")];
        let exclusions = Exclusions {
            devices: vec![ExcludedDevice {
                id: "y".into(),
                name: "Otro".into(),
            }],
            ..Exclusions::default()
        };
        assert!(matches!(
            plan(&["a"], exclusions).targets(&item(&["a"]), &present),
            Err(Error::SharedWithExcluded)
        ));
        // Windows Update instala por su cuenta: solo queda mirar la ficha.
        let mut from_wu = item(&["a"]);
        from_wu.offer.source = Source::WindowsUpdate;
        let none = Exclusions::default;
        assert!(matches!(
            plan(&["a"], none()).targets(&from_wu, &present),
            Err(Error::AffectsOthers(_))
        ));
        assert!(
            plan(&["a", "b"], none())
                .targets(&from_wu, &present)
                .is_ok()
        );
    }

    #[test]
    fn lo_que_cambio_se_ve_en_los_dispositivos() {
        let before = [
            device("a", "x", "1.0"),
            device("b", "y", "1.0"),
            device("c", "z", "1.0"),
        ];
        let mut after = vec![device("a", "x", "2.0"), device("b", "y", "1.0")];
        after[0].problem = Some(10);

        let a = compare(&["a".into()], &before, &after);
        assert!(a.applied && !a.missing);
        assert_eq!(a.problem, Some(10));
        assert_eq!(a.changes.len(), 1);
        // Cambió otro, no el elegido: se anota igual, pero no cuenta como hecho.
        let b = compare(&["b".into()], &before, &after);
        assert!(!b.applied && !b.missing);
        assert_eq!(b.changes.len(), 1);
        assert!(compare(&["c".into()], &before, &after).missing);
    }
}
