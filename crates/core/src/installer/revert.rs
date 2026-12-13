//! Deshace una actualización: quita el driver nuevo y vuelve al anterior.
//!
//! El orden importa. Primero se prepara el anterior y solo entonces se quita el
//! nuevo: si falta algo, no se cambia nada. Los drivers que vienen con Windows
//! no se respaldan porque siguen en el sistema: vuelven solos.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::history::{Change, DriverVersion, Entry, Key, Log, State};
use super::{Outcome, Progress, Stage, compare, describe, settled, setup};
use crate::error::{Error, Result};
use crate::model::Device;
use crate::safety::{self, backup, restore, store};
use crate::{date, devices};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub restore_point: bool,
    /// Descripción del punto, en el idioma de la interfaz.
    pub restore_point_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reverted {
    pub reboot: bool,
    /// Aviso nuevo del dispositivo (código `CM_PROB_*`).
    pub problem: Option<u32>,
}

/// Tarda: llamar en un hilo aparte.
pub fn run(key: &Key, options: &Options, progress: impl Fn(Progress)) -> Result<Reverted> {
    let turn = safety::begin()?;
    let mut log = Log::open(&turn.root)?;
    let entry = log.find(key).cloned().ok_or(Error::NotApplicable)?;
    let present = devices::list_present()?;
    let changes = pending(&entry, &present)?;
    let previous = previous(&turn.root, &entry, &changes)?;

    let step = |stage, done, total| {
        progress(Progress {
            stage,
            update_id: None,
            done,
            total,
        });
    };
    if options.restore_point {
        step(Stage::RestorePoint, 0, None);
        restore::create_in(&turn, &options.restore_point_name)?;
    }
    // El que se va a quitar, para que esto también se pueda deshacer.
    let affected: Vec<Device> = present
        .iter()
        .filter(|d| changes.iter().any(|c| c.instance_id == d.instance_id))
        .cloned()
        .collect();
    let saved = backup::create_in(&turn, &affected, |done, total| {
        step(Stage::Backup, done as u64, Some(total as u64));
    })?;
    if !saved.failed.is_empty() {
        return Err(Error::IncompleteBackup);
    }

    step(Stage::Reverting, 0, None);
    for inf in &previous {
        setup::stage(inf)?;
    }
    log.edit(key, |entry| entry.state = State::Reverting)?;
    let (outcome, reboot, error) = swap(&changes, &previous, &present);
    let gone = outcome.applied || outcome.missing || (error.is_none() && reboot);
    let noted = log.edit(key, |entry| {
        // Si el nuevo sigue puesto, se puede volver a intentar.
        entry.state = if gone {
            State::Reverted
        } else {
            entry_state(&entry.state)
        };
        if gone {
            entry.reverted = Some(date::now_utc());
        }
        entry.reboot = reboot;
    });
    // El cambio ya está hecho: el resultado es el de la reversión.
    if let Err(e) = noted {
        tracing::error!("{e}");
    }
    match error {
        Some(e) => {
            tracing::error!(title = entry.title, "no se pudo revertir: {e}");
            Err(e)
        }
        None => {
            tracing::info!(title = entry.title, reboot, "driver anterior repuesto");
            Ok(Reverted {
                reboot,
                problem: outcome.problem,
            })
        }
    }
}

/// Comprueba si una anotación se puede revertir, sin cambiar nada. Devuelve los
/// `.inf` a los que se volvería. Para diagnóstico: no pide administrador.
pub fn check(entry: &Entry) -> Result<Vec<PathBuf>> {
    let root = store::existing()?.ok_or(Error::NotApplicable)?;
    let changes = pending(entry, &devices::list_present()?)?;
    Ok(previous(&root, entry, &changes)?.into_iter().collect())
}

const fn entry_state(current: &State) -> State {
    match current {
        State::Reverting => State::Installed,
        other => *other,
    }
}

/// Los cambios que se pueden deshacer: los de dispositivos conectados que
/// siguen con el driver que puso esa actualización.
fn pending(entry: &Entry, present: &[Device]) -> Result<Vec<Change>> {
    if entry.state == State::Reverted {
        return Err(Error::NotApplicable);
    }
    let mut changes = Vec::new();
    for change in &entry.changes {
        let Some(device) = present.iter().find(|d| d.instance_id == change.instance_id) else {
            continue;
        };
        if describe(device) != change.after || new_inf(change).is_none() {
            return Err(Error::ChangedSince(change.name.clone()));
        }
        changes.push(change.clone());
    }
    if changes.is_empty() {
        return Err(Error::DeviceMissing);
    }
    // Quitarlo se lo quita a todos los que lo usen.
    let other = present.iter().find(|d| {
        let inf = d.driver.as_ref().and_then(|d| d.inf_name.as_deref());
        inf.is_some_and(|inf| {
            changes
                .iter()
                .any(|c| new_inf(c).is_some_and(|new| new.eq_ignore_ascii_case(inf)))
        }) && !changes.iter().any(|c| c.instance_id == d.instance_id)
    });
    match other {
        Some(device) => Err(Error::AffectsOthers(device.name.clone())),
        None => Ok(changes),
    }
}

/// El driver que hay que quitar. Uno que viene con Windows no se puede.
fn new_inf(change: &Change) -> Option<&str> {
    change
        .after
        .as_ref()?
        .inf_name
        .as_deref()
        .filter(|inf| backup::is_oem_inf(&inf.to_ascii_lowercase()))
}

/// Los `.inf` a los que hay que volver, comprobados. Del respaldo o, si se
/// borró, del almacén de Windows, que suele conservar los anteriores.
fn previous(root: &Path, entry: &Entry, changes: &[Change]) -> Result<BTreeSet<PathBuf>> {
    let mut previous = BTreeSet::new();
    for change in changes {
        let Some(before) = &change.before else {
            continue;
        };
        let Some(inf) = before
            .inf_name
            .as_ref()
            .map(|inf| inf.to_ascii_lowercase())
            .filter(|inf| backup::is_oem_inf(inf))
        else {
            continue;
        };
        let saved = entry
            .backup_id
            .as_deref()
            .and_then(|id| backup::find(root, id, &inf));
        let stored = backup::stored_inf(&inf).ok();
        let usable = saved
            .into_iter()
            .chain(stored)
            .find(|path| is_version(path, change, before))
            .ok_or_else(|| Error::PreviousMissing(change.name.clone()))?;
        setup::verify_inf(&usable)?;
        previous.insert(usable);
    }
    Ok(previous)
}

/// Windows reutiliza los nombres `oem12.inf`: hay que mirar que sea el mismo.
fn is_version(inf: &Path, change: &Change, before: &DriverVersion) -> bool {
    setup::candidate(&change.instance_id, inf)
        .inspect_err(|e| tracing::warn!("{}: {e}", inf.display()))
        .is_ok_and(|found| found.is_some_and(|c| Some(c.version) == before.version))
}

/// Desde aquí nada interrumpe la operación: lo que falle se devuelve junto a
/// cómo quedó todo.
fn swap(
    changes: &[Change],
    previous: &BTreeSet<PathBuf>,
    present: &[Device],
) -> (Outcome, bool, Option<Error>) {
    let ids: Vec<String> = changes.iter().map(|c| c.instance_id.clone()).collect();
    let wanted: Vec<&String> = ids.iter().collect();
    let mut reboot = false;
    let mut error = None;
    let new: BTreeSet<&str> = changes.iter().filter_map(new_inf).collect();
    for inf in new {
        tracing::info!(inf, "quitando el driver nuevo");
        match setup::uninstall(inf) {
            Ok(needed) => reboot |= needed,
            Err(e) => {
                error.get_or_insert(e);
            }
        }
    }
    let mut after = settled(&wanted, error.is_none() && !reboot);
    // Windows elige el mejor de los que quedan, que suele ser el anterior. Si
    // no lo hizo, se le pide.
    if error.is_none() && after.as_ref().is_some_and(|a| !is_back(changes, a)) {
        for inf in previous {
            match setup::install(inf) {
                Ok(needed) => reboot |= needed,
                Err(e) => tracing::warn!(inf = %inf.display(), "{e}"),
            }
        }
        after = settled(&wanted, !reboot);
    }
    let outcome = after
        .as_ref()
        .map(|after| compare(&ids, present, after))
        .unwrap_or_default();
    if error.is_none()
        && !reboot
        && !outcome.missing
        && after.as_ref().is_some_and(|a| !is_back(changes, a))
    {
        error = Some(Error::OtherDriver);
    }
    reboot |= outcome.missing && error.is_none();
    (outcome, reboot, error)
}

/// Todos los conectados tienen otra vez el de antes. El nombre del `.inf` no
/// cuenta: Windows pudo darle otro.
fn is_back(changes: &[Change], after: &[Device]) -> bool {
    let key = |d: &Option<DriverVersion>| {
        d.as_ref()
            .map(|d| (d.provider.clone(), d.version.clone(), d.date.clone()))
    };
    changes.iter().all(|change| {
        after
            .iter()
            .find(|d| d.instance_id == change.instance_id)
            .is_none_or(|d| key(&describe(d)) == key(&change.before))
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::device;
    use super::*;
    use crate::model::Source;

    fn with_inf(id: &str, version: &str, inf: &str) -> Device {
        let mut device = device(id, id, version);
        if let Some(driver) = &mut device.driver {
            driver.inf_name = Some(inf.into());
        }
        device
    }

    fn entry(before: &Device, after: &Device) -> Entry {
        Entry {
            date: "2026-12-13T18:48:12Z".into(),
            source: Source::Catalog,
            update_id: "1".into(),
            title: "Prueba".into(),
            state: State::Installed,
            reboot: false,
            signer: None,
            backup_id: None,
            restore_point: None,
            changes: vec![Change {
                instance_id: after.instance_id.clone(),
                name: after.name.clone(),
                before: describe(before),
                after: describe(after),
            }],
            reverted: None,
        }
    }

    #[test]
    fn solo_si_sigue_el_driver_que_se_instalo() {
        let before = with_inf("a", "1.0", "oem1.inf");
        let after = with_inf("a", "2.0", "oem2.inf");
        let mut entry = entry(&before, &after);
        assert_eq!(
            pending(&entry, std::slice::from_ref(&after)).unwrap().len(),
            1
        );

        let newer = with_inf("a", "3.0", "oem3.inf");
        assert!(matches!(
            pending(&entry, &[newer]),
            Err(Error::ChangedSince(_))
        ));
        assert!(matches!(pending(&entry, &[]), Err(Error::DeviceMissing)));
        // Otro dispositivo se quedaría sin él.
        let other = with_inf("b", "2.0", "OEM2.inf");
        assert!(matches!(
            pending(&entry, &[after.clone(), other]),
            Err(Error::AffectsOthers(_))
        ));
        entry.state = State::Reverted;
        assert!(matches!(
            pending(&entry, &[after]),
            Err(Error::NotApplicable)
        ));
    }

    #[test]
    fn nunca_quita_uno_que_viene_con_windows() {
        let before = with_inf("a", "1.0", "oem1.inf");
        let inbox = with_inf("a", "2.0", "machine.inf");
        let entry = entry(&before, &inbox);
        assert!(pending(&entry, &[inbox]).is_err());
    }

    #[test]
    fn reconoce_el_anterior_aunque_cambie_el_nombre_del_inf() {
        let before = with_inf("a", "1.0", "oem1.inf");
        let after = with_inf("a", "2.0", "oem2.inf");
        let changes = entry(&before, &after).changes;
        assert!(is_back(&changes, &[with_inf("a", "1.0", "oem9.inf")]));
        assert!(!is_back(&changes, &[after]));
    }
}
