//! Registro de lo instalado, en la carpeta protegida: con él se podrá revertir.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::Source;
use crate::safety::store;

const FILE: &str = "history.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Se anota antes de empezar. Si se queda así, la app se cerró de golpe y
    /// no se sabe cómo terminó.
    Started,
    Installed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverVersion {
    pub provider: Option<String>,
    pub version: Option<String>,
    /// `AAAA-MM-DD`
    pub date: Option<String>,
    pub inf_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub instance_id: String,
    pub name: String,
    pub before: Option<DriverVersion>,
    pub after: Option<DriverVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// UTC, `AAAA-MM-DDTHH:MM:SSZ`
    pub date: String,
    pub source: Source,
    pub update_id: String,
    pub title: String,
    pub state: State,
    pub reboot: bool,
    /// Quién firmó el driver, si vino del Catalog.
    pub signer: Option<String>,
    /// Respaldo con los drivers anteriores.
    pub backup_id: Option<String>,
    pub restore_point: Option<u32>,
    pub changes: Vec<Change>,
}

/// Del más reciente al más antiguo.
pub fn list() -> Result<Vec<Entry>> {
    let Some(root) = store::existing()? else {
        return Ok(Vec::new());
    };
    let mut entries = read(&root)?;
    entries.reverse();
    Ok(entries)
}

fn read(root: &Path) -> Result<Vec<Entry>> {
    let io = |e| Error::io("leer el historial", e);
    match std::fs::read(root.join(FILE)) {
        Ok(json) => serde_json::from_slice(&json).map_err(|e| io(e.into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(io(e)),
    }
}

/// Historial abierto para escribir.
pub struct Log<'a> {
    root: &'a Path,
    entries: Vec<Entry>,
}

impl<'a> Log<'a> {
    pub fn open(root: &'a Path) -> Result<Self> {
        Ok(Self {
            root,
            entries: read(root)?,
        })
    }

    /// Anota antes de cambiar nada.
    pub fn start(&mut self, entry: Entry) -> Result<()> {
        self.entries.push(entry);
        self.save()
    }

    /// Completa la última anotación.
    pub fn finish(&mut self, edit: impl FnOnce(&mut Entry)) -> Result<()> {
        if let Some(last) = self.entries.last_mut() {
            edit(last);
        }
        self.save()
    }

    fn save(&self) -> Result<()> {
        serde_json::to_vec_pretty(&self.entries)
            .map_err(std::io::Error::other)
            .and_then(|json| store::write_atomic(&self.root.join(FILE), &json))
            .map_err(|e| Error::io("guardar el historial", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anota_al_empezar_y_al_terminar() {
        let root = std::env::temp_dir().join(format!("driverpilot-hist-{}", std::process::id()));
        let entry = Entry {
            date: "2026-12-13T18:00:00Z".into(),
            source: Source::Catalog,
            update_id: "1".into(),
            title: "Prueba".into(),
            state: State::Started,
            reboot: false,
            signer: None,
            backup_id: None,
            restore_point: Some(128),
            changes: vec![],
        };
        let mut log = Log::open(&root).unwrap();
        log.start(entry.clone()).unwrap();
        assert_eq!(read(&root).unwrap(), [entry]);
        log.finish(|e| e.state = State::Installed).unwrap();
        // Al abrirlo de nuevo se añade, no se pierde lo anterior.
        let again = Log::open(&root).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(again.entries.len(), 1);
        assert_eq!(again.entries[0].state, State::Installed);
    }
}
