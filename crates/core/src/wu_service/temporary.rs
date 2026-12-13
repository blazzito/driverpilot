//! Activa los servicios de Windows Update solo mientras hacen falta y los deja
//! exactamente como estaban, también si la app se cierra de golpe.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{registry, scm};
use crate::error::{Error, Result};
use crate::model::StartType;
use crate::safety::{self, Turn, store};

/// El de Windows Update y el que descarga por él.
const SERVICES: [&str; 2] = ["wuauserv", "BITS"];

/// Cómo estaba un servicio. Solo se anotan los deshabilitados, que son los
/// únicos que se tocan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Original {
    name: String,
    running: bool,
}

/// Mientras exista, los servicios están activados.
pub struct Enabled {
    services: Vec<Original>,
    journal: PathBuf,
    done: bool,
}

impl Enabled {
    /// Lo normal es llamarla para enterarse si falla; `Drop` es la red de
    /// seguridad.
    pub fn restore(mut self) -> Result<()> {
        self.done = true;
        put_back(&self.services, &self.journal)
    }
}

impl Drop for Enabled {
    fn drop(&mut self) {
        if !self.done
            && let Err(e) = put_back(&self.services, &self.journal)
        {
            tracing::error!("{e}");
        }
    }
}

fn journal(root: &Path) -> PathBuf {
    root.join("wu-services.json")
}

/// `None` si ya estaban activados. Si una directiva bloquea Windows Update, no
/// se toca nada: es decisión de quien administra el equipo.
pub fn enable(turn: &Turn) -> Result<Option<Enabled>> {
    if registry::is_blocked() {
        return Err(Error::WuDisabled);
    }
    // Si quedó una nota, es la que sabe cómo estaban de verdad: se repone
    // antes, y si no se puede, no se pisa.
    restore_pending(&turn.root)?;
    let mut services = Vec::new();
    for name in SERVICES {
        let (start, running) = scm::query(name)?;
        if start == StartType::Disabled {
            services.push(Original {
                name: name.to_owned(),
                running,
            });
        }
    }
    if services.is_empty() {
        return Ok(None);
    }
    // Primero se anota: si la app se cierra de golpe, `recover` los repone.
    let journal = journal(&turn.root);
    serde_json::to_vec(&services)
        .map_err(std::io::Error::other)
        .and_then(|json| store::write_atomic(&journal, &json))
        .map_err(|e| Error::io("anotar el estado de los servicios", e))?;
    let enabled = Enabled {
        services,
        journal,
        done: false,
    };
    for service in &enabled.services {
        tracing::warn!(
            servicio = service.name,
            "se activa temporalmente, con permiso"
        );
        scm::set_start_type(&service.name, StartType::Manual).map_err(Error::WuService)?;
    }
    Ok(Some(enabled))
}

/// La nota solo se borra si todos quedaron como estaban.
fn put_back(services: &[Original], journal: &Path) -> Result<()> {
    let mut result = Ok(());
    for service in services {
        match put_back_one(service) {
            Ok(()) => tracing::info!(servicio = service.name, "devuelto a deshabilitado"),
            Err(e) => {
                tracing::error!(servicio = service.name, "no se pudo reponer: {e}");
                result = Err(Error::WuServiceRestore(service.name.clone()));
            }
        }
    }
    if result.is_ok()
        && let Err(e) = std::fs::remove_file(journal)
    {
        tracing::warn!("no se pudo borrar {}: {e}", journal.display());
    }
    result
}

fn put_back_one(service: &Original) -> windows::core::Result<()> {
    // En este orden: si se detuviera antes, Windows podría volver a iniciarlo.
    scm::set_start_type(&service.name, StartType::Disabled)?;
    if !service.running {
        scm::stop(&service.name)?;
    }
    Ok(())
}

/// Repone los servicios si la app se cerró de golpe. Llamar al arrancar.
pub fn recover() {
    // Sin la carpeta no puede haber nota, y no hace falta crearla.
    if !safety::is_elevated() || !matches!(store::existing(), Ok(Some(_))) {
        return;
    }
    // Si otra copia está trabajando, la nota es suya.
    let Ok(turn) = safety::begin() else { return };
    if let Err(e) = restore_pending(&turn.root) {
        tracing::error!("{e}");
    }
}

fn restore_pending(root: &Path) -> Result<()> {
    let journal = journal(root);
    let Some(services) = read(&journal)? else {
        return Ok(());
    };
    tracing::warn!("reponiendo Windows Update tras un cierre inesperado");
    put_back(&services, &journal)
}

/// `None` si no hay nada pendiente.
fn read(journal: &Path) -> Result<Option<Vec<Original>>> {
    let io = |e| Error::io("leer el estado anterior de los servicios", e);
    let json = match std::fs::read(journal) {
        Ok(json) => json,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(e)),
    };
    let services: Vec<Original> = serde_json::from_slice(&json).map_err(|e| io(e.into()))?;
    if services.iter().all(|s| SERVICES.contains(&s.name.as_str())) {
        Ok(Some(services))
    } else {
        Err(io(std::io::Error::other("nombra otros servicios")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_nota_solo_vale_para_los_servicios_de_windows_update() {
        let file = std::env::temp_dir().join(format!("driverpilot-nota-{}", std::process::id()));
        assert_eq!(read(&file).unwrap(), None);
        let check = |json: &str| {
            std::fs::write(&file, json).unwrap();
            read(&file)
        };
        let found = check(r#"[{"name":"BITS","running":false}]"#).unwrap();
        assert_eq!(found.unwrap()[0].name, "BITS");
        // Ilegible o ajena: es un error, no "no hay nada pendiente".
        assert!(check(r#"[{"name":"WinDefend","running":false}]"#).is_err());
        assert!(check("{").is_err());
        std::fs::remove_file(&file).unwrap();
    }
}
