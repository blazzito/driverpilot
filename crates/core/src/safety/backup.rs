//! Respaldo de los drivers instalados, con `pnputil /export-driver`.
//!
//! Windows solo deja exportar los que añadió un fabricante (`oem*.inf`). Los
//! que vienen con Windows no hacen falta: siguen en el sistema y vuelven solos
//! al quitar el nuevo.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Devices::DeviceAndDriverInstallation::SetupGetInfDriverStoreLocationW;
use windows::core::{HSTRING, PCWSTR};

use super::{Turn, begin, store, system};
use crate::date;
use crate::error::{Error, Result};
use crate::model::Device;

const MANIFEST: &str = "manifest.json";
/// Carpetas de trabajo. Nunca se listan: su nombre no es el `id` de nadie.
const CREATING: &str = "parcial";
const DELETING: &str = "borrando";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDriver {
    /// Nombre que le dio Windows (`oem12.inf`). También es el de su carpeta.
    pub inf_name: String,
    /// El del fabricante, con el que se puede volver a instalar.
    pub original_inf: String,
    pub provider: Option<String>,
    pub version: Option<String>,
    /// `AAAA-MM-DD`
    pub date: Option<String>,
    /// Nombres de los dispositivos que lo usaban.
    pub devices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    /// UTC, `AAAA-MM-DDTHH:MM:SSZ`
    pub created: String,
    pub size: u64,
    pub drivers: Vec<BackupDriver>,
    /// Dispositivos cuyo driver no se pudo respaldar.
    pub failed: Vec<String>,
}

/// Lo que se respaldaría, para confirmarlo antes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub drivers: usize,
    pub size: u64,
}

/// `oem12.inf`. Es lo único que se pasa a `pnputil`.
pub(crate) fn is_oem_inf(name: &str) -> bool {
    name.strip_prefix("oem")
        .and_then(|rest| rest.strip_suffix(".inf"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Los drivers de fabricante en uso, sin repetir, con sus dispositivos.
fn in_use(devices: &[Device]) -> BTreeMap<String, (&Device, Vec<String>)> {
    let mut drivers: BTreeMap<String, (&Device, Vec<String>)> = BTreeMap::new();
    for device in devices {
        let Some(inf) = device.driver.as_ref().and_then(|d| d.inf_name.as_ref()) else {
            continue;
        };
        let inf = inf.to_ascii_lowercase();
        if !is_oem_inf(&inf) {
            continue;
        }
        let (_, names) = drivers.entry(inf).or_insert_with(|| (device, Vec::new()));
        if !names.contains(&device.name) {
            names.push(device.name.clone());
        }
    }
    drivers
}

/// El `.inf` original en el almacén de drivers de Windows.
pub(crate) fn stored_inf(inf: &str) -> Result<PathBuf> {
    let mut buffer = [0u16; 1024];
    let mut length = 0;
    // SAFETY: las cadenas y el búfer viven durante la llamada.
    unsafe {
        SetupGetInfDriverStoreLocationW(
            &HSTRING::from(inf),
            None,
            PCWSTR::null(),
            &mut buffer,
            Some(&mut length),
        )
    }
    .map_err(Error::Windows)?;
    // `length` cuenta el cero final.
    let path = buffer
        .get(..(length as usize).saturating_sub(1))
        .unwrap_or_default();
    Ok(PathBuf::from(String::from_utf16_lossy(path)))
}

/// Cuántos drivers hay y cuánto ocupan. Solo lee.
pub fn estimate(devices: &[Device]) -> Estimate {
    let drivers = in_use(devices);
    let size = drivers
        .keys()
        .filter_map(|inf| stored_inf(inf).ok()?.parent().map(folder_size))
        .sum();
    Estimate {
        drivers: drivers.len(),
        size,
    }
}

fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => folder_size(&entry.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Respalda los drivers de fabricante de esos dispositivos. `progress` recibe
/// cuántos van y el total. Tarda: llamar en un hilo aparte.
///
/// Si alguno falla, sigue con los demás y lo anota en `failed`; si fallan
/// todos, es un error.
pub fn create(devices: &[Device], progress: impl Fn(usize, usize)) -> Result<Backup> {
    create_in(&begin()?, devices, progress)
}

/// Con el turno ya reservado.
pub(crate) fn create_in(
    turn: &Turn,
    devices: &[Device],
    progress: impl Fn(usize, usize),
) -> Result<Backup> {
    let drivers = in_use(devices);
    if drivers.is_empty() {
        return Err(Error::NothingToBackUp);
    }
    let root = turn.root.join("backups");
    clean(&root);
    let created = date::now_utc();
    let id = created.replace(':', "-");
    // Con otro nombre hasta terminar: un respaldo a medias nunca se lista.
    let partial = root.join(CREATING);
    std::fs::create_dir_all(&partial).map_err(|e| Error::io("crear la carpeta del respaldo", e))?;

    let total = drivers.len();
    let mut done = Vec::new();
    let mut failed = Vec::new();
    let mut last_error = None;
    for (index, (inf, (device, names))) in drivers.into_iter().enumerate() {
        progress(index, total);
        match export(&inf, &partial) {
            Ok(original_inf) => {
                let driver = device.driver.as_ref();
                done.push(BackupDriver {
                    inf_name: inf,
                    original_inf,
                    provider: driver.and_then(|d| d.provider.clone()),
                    version: driver.and_then(|d| d.version.clone()),
                    date: driver.and_then(|d| d.date.clone()),
                    devices: names,
                });
            }
            Err(e) => {
                tracing::error!(inf, "no se pudo respaldar: {e}");
                let _ = std::fs::remove_dir_all(partial.join(&inf));
                failed.extend(names);
                last_error = Some(e);
            }
        }
    }
    if let (true, Some(e)) = (done.is_empty(), last_error) {
        let _ = std::fs::remove_dir_all(&partial);
        return Err(e);
    }

    let backup = Backup {
        id,
        created,
        size: folder_size(&partial),
        drivers: done,
        failed,
    };
    serde_json::to_vec_pretty(&backup)
        .map_err(std::io::Error::other)
        .and_then(|json| store::write_atomic(&partial.join(MANIFEST), &json))
        .and_then(|()| std::fs::rename(&partial, root.join(&backup.id)))
        .map_err(|e| Error::io("guardar el respaldo", e))?;
    progress(total, total);
    tracing::info!(
        id = backup.id,
        drivers = backup.drivers.len(),
        fallidos = backup.failed.len(),
        bytes = backup.size,
        "respaldo creado"
    );
    Ok(backup)
}

/// Exporta un driver a su propia carpeta y comprueba que quedó completo.
/// Devuelve el nombre original del `.inf`.
fn export(inf: &str, into: &Path) -> Result<String> {
    let original = stored_inf(inf)?
        .file_name()
        .ok_or(Error::IncompleteBackup)?
        .to_string_lossy()
        .into_owned();
    let dir = into.join(inf);
    std::fs::create_dir(&dir).map_err(|e| Error::io("crear la carpeta del respaldo", e))?;
    system::pnputil(&["/export-driver".as_ref(), inf.as_ref(), dir.as_os_str()])?;
    // Sin el catálogo de firmas (.cat) no se podría reinstalar.
    let signed = std::fs::read_dir(&dir)
        .map_err(|e| Error::io("leer el respaldo", e))?
        .flatten()
        .any(|f| {
            f.path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("cat"))
        });
    if signed && dir.join(&original).is_file() {
        Ok(original)
    } else {
        Err(Error::IncompleteBackup)
    }
}

/// Los respaldos guardados, del más reciente al más antiguo.
pub fn list() -> Result<Vec<Backup>> {
    Ok(match store::existing()? {
        Some(root) => list_in(&root.join("backups")),
        None => Vec::new(),
    })
}

/// El `.inf` original de un driver respaldado, si sigue ahí.
pub(crate) fn find(root: &Path, id: &str, inf: &str) -> Option<PathBuf> {
    let root = root.join("backups");
    let backup = list_in(&root).into_iter().find(|b| b.id == id)?;
    let driver = backup.drivers.iter().find(|d| d.inf_name == inf)?;
    let path = root.join(id).join(inf).join(&driver.original_inf);
    path.is_file().then_some(path)
}

fn list_in(dir: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut backups: Vec<Backup> = entries
        .flatten()
        .filter_map(|entry| {
            let json = std::fs::read(entry.path().join(MANIFEST)).ok()?;
            let backup: Backup = serde_json::from_slice(&json).ok()?;
            // La carpeta manda: `id` es la ruta que después se borra.
            (entry.file_name().to_str() == Some(&backup.id)).then_some(backup)
        })
        .collect();
    backups.sort_by(|a, b| b.created.cmp(&a.created));
    backups
}

/// Quita lo que dejó una operación cortada. Si no puede, la siguiente lo
/// vuelve a intentar.
fn clean(root: &Path) {
    for name in [CREATING, DELETING] {
        match std::fs::remove_dir_all(root.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!(name, "no se pudo limpiar: {e}");
            }
            _ => {}
        }
    }
}

/// Borra un respaldo. Solo admite uno de los que devuelve `list`.
pub fn delete(id: &str) -> Result<()> {
    let turn = begin()?;
    let root = turn.root.join("backups");
    clean(&root);
    if !list_in(&root).iter().any(|b| b.id == id) {
        return Err(Error::UnknownBackup);
    }
    // Primero se aparta, de una vez: si el borrado se corta, no queda en la
    // lista un respaldo al que le faltan archivos.
    std::fs::rename(root.join(id), root.join(DELETING))
        .map_err(|e| Error::io("borrar el respaldo", e))?;
    clean(&root);
    tracing::info!(id, "respaldo borrado");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, InstalledDriver};

    fn device(name: &str, inf: &str) -> Device {
        Device {
            instance_id: name.into(),
            name: name.into(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category: Category::Other,
            physical: true,
            hardware_ids: vec![],
            compatible_ids: vec![],
            driver: Some(InstalledDriver {
                provider: None,
                version: None,
                date: None,
                inf_name: Some(inf.into()),
                matching_id: None,
                rank: None,
            }),
            problem: None,
        }
    }

    #[test]
    fn solo_los_de_fabricante_y_sin_repetir() {
        let devices = [
            device("Wi-Fi", "OEM12.inf"),
            device("Wi-Fi", "oem12.inf"),
            device("Bluetooth", "oem12.inf"),
            device("Disco", "disk.inf"),
        ];
        let drivers = in_use(&devices);
        assert_eq!(drivers.len(), 1);
        assert_eq!(drivers["oem12.inf"].1, ["Wi-Fi", "Bluetooth"]);
    }

    #[test]
    fn a_pnputil_solo_llegan_nombres_validos() {
        assert!(is_oem_inf("oem7.inf"));
        for bad in [
            "*",
            "oem.inf",
            "disk.inf",
            r"..\oem1.inf",
            "oem1.inf /x",
            "oem1a.inf",
        ] {
            assert!(!is_oem_inf(bad), "{bad}");
        }
    }

    #[test]
    fn lista_solo_los_completos_y_ordenados() {
        let root = std::env::temp_dir().join(format!("driverpilot-backup-{}", std::process::id()));
        let save = |folder: &str, id: &str| {
            let backup = Backup {
                id: id.into(),
                created: id.into(),
                size: 1,
                drivers: vec![],
                failed: vec![],
            };
            let json = serde_json::to_vec(&backup).unwrap();
            store::write_atomic(&root.join(folder).join(MANIFEST), &json).unwrap();
        };
        save("2026-01-01", "2026-01-01");
        save("2026-12-13", "2026-12-13");
        // Un manifiesto que apunta a otra carpeta no es de fiar.
        save("2026-06-06", r"..\otra");
        save(CREATING, "2026-07-07");
        save(DELETING, "2026-08-08");

        let ids: Vec<_> = list_in(&root).into_iter().map(|b| b.id).collect();
        clean(&root);
        assert!(!root.join(CREATING).exists() && !root.join(DELETING).exists());
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(ids, ["2026-12-13", "2026-01-01"]);
    }
}
