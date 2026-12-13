//! Descarga de un paquete del Catalog, comprobada contra el SHA-256 que
//! publica Microsoft.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::{Client, StatusCode, Url};
use sha2::{Digest, Sha256};

use super::client::{HOST, body, network};
use crate::error::{Error, Result};

/// Los paquetes más grandes (gráficos) rondan 1 GB.
const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Para todo el archivo; que se quede parado lo corta antes el cliente.
const TIMEOUT: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    /// En base64, como lo da el Catalog.
    pub sha256: String,
}

/// Los `.cab` de una ficha.
pub async fn packages(http: &Client, update_id: &str) -> Result<Vec<Package>> {
    if !is_update_id(update_id) {
        return Err(Error::CatalogFormat);
    }
    let query = format!(
        r#"[{{"size":0,"languages":"","uidInfo":"{update_id}","updateID":"{update_id}"}}]"#
    );
    let url = Url::parse_with_params(
        &format!("{HOST}/DownloadDialog.aspx"),
        [("updateIDs", query)],
    )
    .map_err(|e| Error::CatalogNetwork(e.to_string()))?;
    // El Catalog solo contesta a POST, con los datos en un formulario.
    let form = url.query().unwrap_or_default().to_owned();
    let mut target = url;
    target.set_query(None);
    let request = http
        .post(target)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form);
    parse(&body(request).await?)
}

/// Un GUID. También es el nombre de la carpeta donde se descarga.
pub fn is_update_id(id: &str) -> bool {
    id.len() == 36
        && id.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// La página lleva los enlaces en un script, una asignación por línea:
/// `downloadInformation[0].files[0].url = 'https://…';`
fn parse(html: &str) -> Result<Vec<Package>> {
    let value = |index: usize, key: &str| {
        let start = format!("downloadInformation[0].files[{index}].{key} = '");
        html.lines()
            .find_map(|line| line.trim().strip_prefix(&start)?.strip_suffix("';"))
    };
    let mut packages = Vec::new();
    for index in 0.. {
        let Some(url) = value(index, "url") else {
            break;
        };
        // Junto al paquete puede haber otros archivos, como notas.
        if !url.to_ascii_lowercase().ends_with(".cab") {
            continue;
        }
        let sha256 = value(index, "sha256").filter(|h| !h.is_empty());
        packages.push(Package {
            url: trusted_url(url)?.into(),
            // Sin él no se podría comprobar: no se usa.
            sha256: sha256.ok_or(Error::CatalogFormat)?.to_owned(),
        });
    }
    if packages.is_empty() {
        return Err(Error::CatalogFormat);
    }
    Ok(packages)
}

/// Solo servidores de Microsoft y siempre cifrado.
fn trusted_url(text: &str) -> Result<Url> {
    let rejected = || Error::DownloadRejected(format!("enlace inesperado: {text}"));
    let mut url = Url::parse(text).map_err(|_| rejected())?;
    if url.scheme() == "http" {
        url.set_scheme("https").map_err(|()| rejected())?;
    }
    let microsoft = url.host_str().is_some_and(|host| {
        host == "download.windowsupdate.com"
            || [".download.windowsupdate.com", ".microsoft.com"]
                .iter()
                .any(|domain| host.ends_with(domain))
    });
    if microsoft && url.scheme() == "https" && url.username().is_empty() && url.port().is_none() {
        Ok(url)
    } else {
        Err(rejected())
    }
}

/// Descarga a `dir/<número>.cab`. `progress` recibe los bytes que van y el
/// total, si se conoce. Si el contenido no coincide, no queda el archivo.
pub async fn fetch(
    http: &Client,
    package: &Package,
    dir: &Path,
    name: &str,
    progress: &(dyn Fn(u64, Option<u64>) + Sync),
) -> Result<PathBuf> {
    let file = dir.join(name);
    let result = write(http, package, &file, progress).await;
    if result.is_err() {
        let _ = std::fs::remove_file(&file);
    }
    result.map(|()| file)
}

async fn write(
    http: &Client,
    package: &Package,
    file: &Path,
    progress: &(dyn Fn(u64, Option<u64>) + Sync),
) -> Result<()> {
    let io = |e| Error::io("guardar la descarga", e);
    let mut response = http
        .get(trusted_url(&package.url)?)
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(network)?;
    if response.status() != StatusCode::OK {
        return Err(Error::CatalogNetwork(response.status().to_string()));
    }
    let total = response.content_length();
    let mut out = std::fs::File::create(file).map_err(io)?;
    let mut hash = Sha256::new();
    let mut done = 0;
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        done += chunk.len() as u64;
        if done > MAX_BYTES {
            return Err(Error::DownloadRejected("demasiado grande".into()));
        }
        hash.update(&chunk);
        out.write_all(&chunk).map_err(io)?;
        progress(done, total);
    }
    out.sync_all().map_err(io)?;
    if STANDARD.encode(hash.finalize()) == package.sha256 {
        Ok(())
    } else {
        Err(Error::DownloadRejected(
            "el contenido no coincide con el que publica Microsoft".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIALOG: &str = include_str!("../../../tests/fixtures/catalog/download-amdgpio.html");

    #[test]
    fn enlace_y_hash_de_la_pagina_real() {
        let packages = parse(DIALOG).unwrap();
        assert_eq!(packages.len(), 1);
        assert!(
            packages[0]
                .url
                .starts_with("https://catalog.s.download.windowsupdate.com/")
        );
        assert_eq!(
            packages[0].sha256,
            "jr2qRofXiNrqjOduMjayIaZRvmLlaj4lY7/QRF2kKl4="
        );
    }

    #[test]
    fn sin_enlace_o_sin_hash_es_un_error() {
        assert!(matches!(parse("<html></html>"), Err(Error::CatalogFormat)));
        let no_hash = DIALOG.replace("files[0].sha256", "files[0].otro");
        assert!(matches!(parse(&no_hash), Err(Error::CatalogFormat)));
    }

    #[test]
    fn solo_servidores_de_microsoft() {
        let ok = |url| trusted_url(url).map(String::from).ok();
        assert_eq!(
            ok("http://catalog.s.download.windowsupdate.com/a.cab").as_deref(),
            Some("https://catalog.s.download.windowsupdate.com/a.cab")
        );
        assert!(ok("https://download.windowsupdate.com/a.cab").is_some());
        for bad in [
            "https://example.com/a.cab",
            "https://download.windowsupdate.com.example.com/a.cab",
            "https://falso-microsoft.com/a.cab",
            "https://download.microsoft.com@example.com/a.cab",
            "https://download.microsoft.com:8443/a.cab",
            "file:///C:/a.cab",
        ] {
            assert_eq!(ok(bad), None, "{bad}");
        }
        let hijacked = DIALOG.replace("catalog.s.download.windowsupdate.com", "example.com");
        assert!(matches!(parse(&hijacked), Err(Error::DownloadRejected(_))));
    }

    #[test]
    fn el_identificador_es_un_guid() {
        assert!(is_update_id("504ddd01-f0bb-4dd2-b876-3621ccd6cf93"));
        assert!(!is_update_id(r"..\..\504ddd01-f0bb-4dd2-b876-3621"));
        assert!(!is_update_id(""));
    }
}
