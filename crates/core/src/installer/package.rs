//! De un `.cab` descargado a los `.inf` que sirven para este PC.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use super::setup::{self, Candidate};
use crate::error::{Error, Result};
use crate::matching;
use crate::model::{Device, DriverOffer, Verdict};
use crate::safety::exclusions::Exclusions;
use crate::safety::system;

/// Un `.inf` comprobado, listo para instalar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    pub inf: PathBuf,
    pub signer: String,
    /// La que declara el `.inf`, que es la que cuenta.
    pub version: String,
    pub date: Option<String>,
    pub provider: Option<String>,
    /// `instance_id` de los dispositivos a los que Windows se lo pondrá.
    pub targets: Vec<String>,
}

/// Lo que eligió el usuario, para comparar con lo que haría Windows.
pub struct Choice<'a> {
    pub offer: &'a DriverOffer,
    /// Los dispositivos de esta actualización.
    pub device_ids: &'a [String],
    /// Los de todas las actualizaciones elegidas.
    pub selected: &'a HashSet<String>,
    pub exclusions: &'a Exclusions,
}

/// Comprueba la firma del paquete y lo extrae en `into`.
pub fn extract(cab: &Path, into: &Path) -> Result<()> {
    setup::verify_signature(cab)?;
    std::fs::create_dir_all(into).map_err(|e| Error::io("extraer el paquete", e))?;
    // Para los `.cab` de Microsoft basta con la herramienta de Windows.
    let code = system::run(
        "expand.exe",
        &["-F:*".as_ref(), cab.as_os_str(), into.as_os_str()],
    )?;
    if code == 0 {
        Ok(())
    } else {
        Err(Error::Extract(code))
    }
}

/// Los `.inf` del paquete que hay que instalar: el mejor para cada dispositivo
/// elegido. Windows instala en todo lo compatible que mejore, así que se le
/// pregunta por todos los conectados: si cambiaría alguno que el usuario no
/// eligió, no se instala. Lo que decía la ficha no basta.
pub fn inspect(dir: &Path, present: &[Device], choice: &Choice) -> Result<Vec<Ready>> {
    let mut found = Vec::new();
    let mut unreadable = None;
    for inf in infs(dir) {
        // Uno ilegible no impide usar los demás, pero ese no se instala.
        match reach(&inf, present) {
            Ok(reached) => found.push((inf, reached)),
            Err(e) => {
                tracing::warn!("no se usa {}: {e}", inf.display());
                unreadable.get_or_insert(e);
            }
        }
    }
    let picked = match pick(&found, choice) {
        Err(Error::NoMatchingInf) => return Err(unreadable.unwrap_or(Error::NoMatchingInf)),
        other => other?,
    };
    picked
        .into_iter()
        .map(|(index, targets)| {
            let (inf, reached) = &found[index];
            // Solo importa la firma de lo que se va a instalar.
            let signer = setup::verify_inf(inf)?;
            let used = reached
                .iter()
                .find(|(device, _)| targets.contains(&device.instance_id))
                .map(|(_, candidate)| candidate.clone())
                .ok_or(Error::NoMatchingInf)?;
            Ok(Ready {
                inf: inf.clone(),
                signer,
                version: used.version,
                date: used.date,
                provider: used.provider,
                targets,
            })
        })
        .collect()
}

type Reached<'a> = Vec<(&'a Device, Candidate)>;

/// Los dispositivos conectados para los que sirve el `.inf`.
fn reach<'a>(inf: &Path, present: &'a [Device]) -> Result<Reached<'a>> {
    let mut reached = Vec::new();
    if setup::is_extension(inf)? {
        return Ok(reached);
    }
    for device in present {
        if let Some(candidate) = setup::candidate(&device.instance_id, inf)? {
            reached.push((device, candidate));
        }
    }
    Ok(reached)
}

/// Posición de cada `.inf` elegido y los dispositivos que lo recibirán.
fn pick(found: &[(PathBuf, Reached)], choice: &Choice) -> Result<Vec<(usize, Vec<String>)>> {
    let mut picked = BTreeSet::new();
    let mut failure = Error::NoMatchingInf;
    for id in choice.device_ids {
        let mut best: Option<(usize, &Candidate)> = None;
        for (index, (_, reached)) in found.iter().enumerate() {
            let Some((device, candidate)) = reached.iter().find(|(d, _)| d.instance_id == *id)
            else {
                continue;
            };
            if !improves(device, candidate, choice.offer) {
                failure = Error::NotApplicable;
            } else if !windows_prefers(device, candidate) {
                failure = Error::NotApplied;
            } else if best.is_none_or(|(_, other)| preference(candidate, other).is_lt()) {
                best = Some((index, candidate));
            }
        }
        picked.extend(best.map(|(index, _)| index));
    }
    if picked.is_empty() {
        return Err(failure);
    }
    picked
        .into_iter()
        .map(|index| Ok((index, targets(&found[index].1, choice)?)))
        .collect()
}

/// Los dispositivos a los que Windows se lo pondría, si todos son aceptables.
fn targets(reached: &[(&Device, Candidate)], choice: &Choice) -> Result<Vec<String>> {
    let mut targets = Vec::new();
    for (device, candidate) in reached {
        if !windows_prefers(device, candidate) {
            continue;
        }
        let real = real_offer(candidate, choice.offer);
        if choice.exclusions.reason(device, &real).is_some() {
            return Err(Error::SharedWithExcluded);
        }
        if !choice.selected.contains(&device.instance_id)
            || !improves(device, candidate, choice.offer)
        {
            return Err(Error::AffectsOthers(device.name.clone()));
        }
        targets.push(device.instance_id.clone());
    }
    Ok(targets)
}

/// La ficha, con lo que de verdad declara el `.inf`.
fn real_offer(candidate: &Candidate, offer: &DriverOffer) -> DriverOffer {
    DriverOffer {
        version: Some(candidate.version.clone()),
        date: candidate.date.clone(),
        provider: candidate.provider.clone(),
        ..offer.clone()
    }
}

/// Según nuestras reglas.
fn improves(device: &Device, candidate: &Candidate, offer: &DriverOffer) -> bool {
    matching::judge(device, &real_offer(candidate, offer))
        .is_some_and(|m| m.verdict == Verdict::Recommended)
}

/// El byte alto del rango puntúa la firma. Un `.inf` que aún no está en Windows
/// puede salir peor solo por eso, y aquí la firma ya se exige aparte.
const fn fit(rank: u32) -> u32 {
    rank & 0x00FF_FFFF
}

/// Según Windows: primero el rango, luego la fecha y por último la versión. Si
/// falta algún dato, se supone que sí lo cambiaría.
fn windows_prefers(device: &Device, candidate: &Candidate) -> bool {
    let Some(installed) = &device.driver else {
        return true;
    };
    let Some(rank) = installed.rank else {
        return true;
    };
    let by_date = || match (&candidate.date, &installed.date) {
        (Some(new), Some(old)) => new.cmp(old),
        _ => Ordering::Greater,
    };
    let by_version = || {
        installed
            .version
            .as_deref()
            .and_then(|old| matching::compare_versions(&candidate.version, old))
            .unwrap_or(Ordering::Greater)
    };
    fit(rank)
        .cmp(&fit(candidate.rank))
        .then_with(by_date)
        .then_with(by_version)
        .is_gt()
}

/// Menor es mejor.
fn preference(a: &Candidate, b: &Candidate) -> Ordering {
    fit(a.rank)
        .cmp(&fit(b.rank))
        .then_with(|| b.date.cmp(&a.date))
        .then_with(|| matching::compare_versions(&b.version, &a.version).unwrap_or(Ordering::Equal))
}

fn infs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => found.extend(infs(&path)),
            Ok(kind) if kind.is_file() && has_inf_extension(&path) => found.push(path),
            // Ni enlaces ni lo que no se puede leer.
            _ => {}
        }
    }
    found.sort();
    found
}

fn has_inf_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("inf"))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{device, item};
    use super::*;
    use crate::safety::exclusions::ExcludedDevice;

    const GOOD: u32 = 0x00FF_0001;

    fn candidate(version: &str, rank: u32) -> Candidate {
        Candidate {
            provider: Some("AMD".into()),
            version: version.into(),
            date: Some("2026-03-22".into()),
            rank,
        }
    }

    fn ranked(id: &str, version: &str, rank: u32) -> Device {
        let mut device = device(id, id, version);
        if let Some(driver) = &mut device.driver {
            driver.rank = Some(rank);
        }
        device
    }

    /// `chosen` son los marcados; cada `.inf`, a quién sirve y con qué.
    fn run(
        chosen: &[&str],
        exclusions: &Exclusions,
        infs: &[Vec<(&Device, Candidate)>],
    ) -> Result<Vec<(usize, Vec<String>)>> {
        let item = item(chosen);
        let found: Vec<_> = infs.iter().map(|r| (PathBuf::new(), r.clone())).collect();
        pick(
            &found,
            &Choice {
                offer: &item.offer,
                device_ids: &item.device_ids,
                selected: &item.device_ids.iter().cloned().collect(),
                exclusions,
            },
        )
    }

    #[test]
    fn se_niega_si_windows_cambiaria_uno_sin_marcar() {
        let (a, b) = (
            ranked("a", "2.2.0.136", GOOD),
            ranked("b", "2.2.0.136", GOOD),
        );
        let new = candidate("2.2.0.137", GOOD);
        let inf = [vec![(&a, new.clone()), (&b, new.clone())]];
        let initial = Exclusions::default();
        assert!(matches!(
            run(&["a"], &initial, &inf),
            Err(Error::AffectsOthers(_))
        ));
        assert_eq!(
            run(&["a", "b"], &initial, &inf).unwrap(),
            [(0, vec!["a".to_owned(), "b".to_owned()])]
        );
        let exclusions = Exclusions {
            devices: vec![ExcludedDevice {
                id: "b".into(),
                name: "Otro".into(),
            }],
            ..initial
        };
        assert!(matches!(
            run(&["a"], &exclusions, &inf),
            Err(Error::SharedWithExcluded)
        ));
        // Si el otro ya tiene algo mejor, Windows no lo toca.
        let b = ranked("b", "2.2.0.136", 0x00FF_0000);
        let inf = [vec![(&a, new.clone()), (&b, new)]];
        assert_eq!(
            run(&["a"], &exclusions, &inf).unwrap(),
            [(0, vec!["a".to_owned()])]
        );
    }

    #[test]
    fn elige_un_solo_inf_por_dispositivo() {
        let a = ranked("a", "2.2.0.136", GOOD);
        let infs = [
            vec![(&a, candidate("2.2.0.137", GOOD))],
            vec![(&a, candidate("2.2.0.138", GOOD))],
            vec![],
        ];
        let picked = run(&["a"], &Exclusions::default(), &infs).unwrap();
        assert_eq!(picked, [(1, vec!["a".to_owned()])]);
    }

    #[test]
    fn explica_por_que_no_hay_nada_que_instalar() {
        let a = ranked("a", "2.2.0.136", GOOD);
        let none = Exclusions::default();
        assert!(matches!(
            run(&["a"], &none, &[vec![]]),
            Err(Error::NoMatchingInf)
        ));
        let older = [vec![(&a, candidate("2.2.0.135", GOOD))]];
        assert!(matches!(
            run(&["a"], &none, &older),
            Err(Error::NotApplicable)
        ));
        let worse = [vec![(&a, candidate("2.2.0.137", GOOD + 1))]];
        assert!(matches!(run(&["a"], &none, &worse), Err(Error::NotApplied)));
    }

    #[test]
    fn la_firma_no_cuenta_en_el_rango() {
        let a = ranked("a", "2.2.0.136", GOOD);
        assert!(windows_prefers(
            &a,
            &candidate("2.2.0.137", 0x0D00_0000 | GOOD)
        ));
    }
}
