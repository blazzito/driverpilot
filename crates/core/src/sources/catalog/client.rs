//! Peticiones al Catalog, al ritmo que admite y sin repetirse.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{ACCEPT_LANGUAGE, HeaderMap, HeaderValue};
use reqwest::{RequestBuilder, StatusCode, Url, redirect};
use tokio::sync::{OnceCell, Semaphore};
use tokio::time::Instant;

use super::download;
use super::parser::{self, Details, Page};
use crate::error::{Error, Result};

pub(super) const HOST: &str = "https://www.catalog.update.microsoft.com";
const CONCURRENT: usize = 4;
const ATTEMPTS: u32 = 3;
/// Las páginas normales rondan los 150 KB.
const MAX_BYTES: usize = 4 * 1024 * 1024;
const CACHE_TIME: Duration = Duration::from_secs(60 * 60);

/// El Catalog limita la frecuencia de las búsquedas (no la de las fichas) sin
/// publicar la cifra: 15 seguidas ya pueden bastar para que las rechace unos
/// minutos, e insistir lo alarga. Por eso van de una en una y espaciadas; aun
/// así suele pedir una pausa cada 25 o 30, y 90 segundos no le bastan.
const SEARCH_INTERVAL: Duration = Duration::from_secs(4);
/// Esperas cuando pide parar. Si tras la última sigue igual, se abandona.
const BUSY_PAUSES: [Duration; 2] = [Duration::from_secs(180), Duration::from_secs(300)];
const GIVE_UP_FOR: Duration = Duration::from_secs(5 * 60);

pub struct Client {
    http: reqwest::Client,
    slots: Semaphore,
    pacer: tokio::sync::Mutex<Pacer>,
    paused_until: Mutex<Option<Instant>>,
    searches: Cache<Page>,
    details: Cache<Details>,
    empty: EmptyQueries,
}

impl Client {
    /// `empty_file`: dónde recordar los IDs sin resultados. Sin él, cada
    /// sesión empieza de cero.
    pub fn new(empty_file: Option<PathBuf>) -> Result<Self> {
        // Los avisos del servidor se reconocen por su texto en inglés.
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en"));
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .https_only(true)
            // Las redirecciones llevan a páginas de error: nunca seguirlas.
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(40))
            .timeout(Duration::from_secs(40))
            .build()
            .map_err(network)?;
        Ok(Self {
            http,
            slots: Semaphore::new(CONCURRENT),
            pacer: tokio::sync::Mutex::default(),
            paused_until: Mutex::default(),
            searches: Cache::default(),
            details: Cache::default(),
            empty: EmptyQueries::load(empty_file),
        })
    }

    pub async fn search(&self, query: &str) -> Result<Arc<Page>> {
        let cell = self.searches.cell(query);
        let page = cell
            .get_or_try_init(|| async {
                if self.empty.contains(query) {
                    return Ok(Arc::default());
                }
                let url = url("/Search.aspx", "q", query)?;
                let page = self.paced(url).await?;
                if page.rows.is_empty() {
                    self.empty.add(query);
                }
                Ok(Arc::new(page))
            })
            .await?;
        Ok(Arc::clone(page))
    }

    pub async fn details(&self, update_id: &str) -> Result<Arc<Details>> {
        let cell = self.details.cell(update_id);
        let details = cell
            .get_or_try_init(|| async {
                let url = url("/ScopedViewInline.aspx", "updateid", update_id)?;
                self.fetch(url, parser::details_page).await.map(Arc::new)
            })
            .await?;
        Ok(Arc::clone(details))
    }

    /// Cuánto falta para seguir, si el servidor pidió esperar.
    pub fn pause_left(&self) -> Option<Duration> {
        let until = *self
            .paused_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        until
            .map(|u| u.saturating_duration_since(Instant::now()))
            .filter(|left| !left.is_zero())
    }

    fn set_paused_until(&self, until: Instant) {
        *self
            .paused_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(until);
    }

    /// Guarda en disco los IDs sin resultados.
    pub fn save(&self) {
        self.empty.save();
    }

    /// Una búsqueda, cuando le toque. Las demás esperan a que termine, también
    /// durante las pausas: así nadie insiste mientras el servidor pide parar.
    async fn paced(&self, url: Url) -> Result<Page> {
        let mut pacer = self.pacer.lock().await;
        if pacer.given_up(Instant::now()) {
            return Err(Error::CatalogBusy);
        }
        let mut pauses = BUSY_PAUSES.iter();
        loop {
            tokio::time::sleep_until(pacer.next).await;
            let result = self.fetch(url.clone(), parser::search_page).await;
            pacer.next = Instant::now() + SEARCH_INTERVAL;
            match (result, pauses.next()) {
                (Err(Error::CatalogBusy), Some(pause)) => {
                    tracing::warn!(segundos = pause.as_secs(), "el Catalog pide esperar");
                    pacer.next = Instant::now() + *pause;
                    self.set_paused_until(pacer.next);
                }
                (Err(Error::CatalogBusy), None) => {
                    tracing::warn!("el Catalog sigue pidiendo esperar: se abandona");
                    pacer.give_up_until = Some(Instant::now() + GIVE_UP_FOR);
                    return Err(Error::CatalogBusy);
                }
                (other, _) => return other,
            }
        }
    }

    /// Reintenta los fallos de red y las páginas que no se reconocen, que a
    /// veces son un error pasajero.
    async fn fetch<T>(&self, url: Url, parse: fn(&str) -> Result<T>) -> Result<T> {
        let mut attempt = 1;
        loop {
            let result = match self.get(url.clone()).await {
                Ok(html) => parse(&html),
                Err(e) => Err(e),
            };
            match result {
                Err(Error::CatalogBusy) => return Err(Error::CatalogBusy),
                Err(e) if attempt < ATTEMPTS => {
                    tracing::debug!(attempt, "se reintenta: {e}");
                    tokio::time::sleep(SEARCH_INTERVAL * attempt).await;
                    attempt += 1;
                }
                other => return other,
            }
        }
    }

    async fn get(&self, url: Url) -> Result<String> {
        let _slot = self
            .slots
            .acquire()
            .await
            .map_err(|e| Error::CatalogNetwork(e.to_string()))?;
        tracing::debug!(url = %url, "petición");
        body(self.http.get(url)).await
    }

    /// Descarga los paquetes de una ficha en `root/<update_id>/` y comprueba su
    /// contenido. `progress` recibe los bytes que van y el total.
    pub async fn download(
        &self,
        update_id: &str,
        root: &Path,
        progress: &(dyn Fn(u64, Option<u64>) + Sync),
    ) -> Result<Vec<PathBuf>> {
        let packages = download::packages(&self.http, update_id).await?;
        let dir = root.join(update_id);
        std::fs::create_dir_all(&dir).map_err(|e| Error::io("guardar la descarga", e))?;
        let mut files = Vec::new();
        for (index, package) in packages.iter().enumerate() {
            let name = format!("{index}.cab");
            files.push(download::fetch(&self.http, package, &dir, &name, progress).await?);
        }
        tracing::info!(update_id, archivos = files.len(), "descarga comprobada");
        Ok(files)
    }
}

/// Envía la petición y devuelve la página.
pub(super) async fn body(request: RequestBuilder) -> Result<String> {
    let mut response = request.send().await.map_err(network)?;
    match response.status() {
        StatusCode::OK => {}
        StatusCode::TOO_MANY_REQUESTS => return Err(Error::CatalogBusy),
        // Así responde cuando no encuentra la ficha o falla por dentro.
        s if s.is_redirection() => return Err(Error::CatalogFormat),
        s => return Err(Error::CatalogNetwork(s.to_string())),
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BYTES {
            return Err(Error::CatalogFormat);
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn url(path: &str, key: &str, value: &str) -> Result<Url> {
    Url::parse_with_params(&format!("{HOST}{path}"), [(key, value)])
        .map_err(|e| Error::CatalogNetwork(e.to_string()))
}

pub(super) fn network(error: reqwest::Error) -> Error {
    let error = error.without_url();
    let cause = std::error::Error::source(&error)
        .map(|s| format!(": {s}"))
        .unwrap_or_default();
    Error::CatalogNetwork(format!("{error}{cause}"))
}

/// Cuándo puede salir la siguiente búsqueda.
struct Pacer {
    next: Instant,
    give_up_until: Option<Instant>,
}

impl Default for Pacer {
    fn default() -> Self {
        Self {
            next: Instant::now(),
            give_up_until: None,
        }
    }
}

impl Pacer {
    fn given_up(&self, now: Instant) -> bool {
        self.give_up_until.is_some_and(|until| now < until)
    }
}

/// Memoria de la sesión. Si dos piden lo mismo a la vez, solo sale una
/// petición; si falla, no se guarda.
struct Cache<V>(Mutex<HashMap<String, (Instant, Pending<V>)>>);

/// Un resultado que ya está o que alguien está pidiendo.
type Pending<V> = Arc<OnceCell<Arc<V>>>;

impl<V> Default for Cache<V> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<V> Cache<V> {
    fn cell(&self, key: &str) -> Pending<V> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = map
            .entry(key.to_owned())
            .or_insert_with(|| (Instant::now(), Arc::default()));
        if entry.0.elapsed() > CACHE_TIME {
            *entry = (Instant::now(), Arc::default());
        }
        Arc::clone(&entry.1)
    }
}

/// IDs que no dieron resultados, con la fecha (segundos desde 1970). Muchos
/// dispositivos nunca están en el Catalog: así no se preguntan cada vez.
struct EmptyQueries {
    file: Option<PathBuf>,
    known: Mutex<HashMap<String, u64>>,
}

impl EmptyQueries {
    const KEEP: u64 = 7 * 24 * 60 * 60;

    /// Un archivo ausente o dañado equivale a uno vacío.
    fn load(file: Option<PathBuf>) -> Self {
        let now = unix_now();
        let mut known = file.as_deref().and_then(read_json).unwrap_or_default();
        known.retain(|_, saved| *saved <= now && now - *saved < Self::KEEP);
        Self {
            file,
            known: Mutex::new(known),
        }
    }

    fn contains(&self, query: &str) -> bool {
        self.known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(query)
    }

    fn add(&self, query: &str) {
        self.known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(query.to_owned(), unix_now());
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let result = serde_json::to_vec(&*known)
            .map_err(std::io::Error::other)
            .and_then(|json| {
                if let Some(dir) = file.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(file, json)
            });
        if let Err(e) = result {
            tracing::warn!("no se pudo guardar la memoria del Catalog: {e}");
        }
    }
}

fn read_json(file: &Path) -> Option<HashMap<String, u64>> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tras_abandonar_no_insiste_durante_un_rato() {
        let now = Instant::now();
        let pacer = Pacer {
            next: now,
            give_up_until: Some(now + GIVE_UP_FOR),
        };
        assert!(pacer.given_up(now));
        assert!(!pacer.given_up(now + GIVE_UP_FOR));
        assert!(!Pacer::default().given_up(now));
    }

    #[test]
    fn olvida_lo_antiguo_y_tolera_archivos_danados() {
        let dir = std::env::temp_dir().join(format!("driverpilot-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("empty.json");
        let old = unix_now() - EmptyQueries::KEEP - 1;
        std::fs::write(
            &file,
            format!(r#"{{"viejo":{old},"nuevo":{}}}"#, unix_now()),
        )
        .unwrap();
        let queries = EmptyQueries::load(Some(file.clone()));
        assert!(queries.contains("nuevo") && !queries.contains("viejo"));
        queries.add("otro");
        queries.save();
        assert!(EmptyQueries::load(Some(file.clone())).contains("otro"));

        std::fs::write(&file, "{roto").unwrap();
        assert!(!EmptyQueries::load(Some(file)).contains("nuevo"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
