//! Lee el HTML del Catalog. Lógica pura: Microsoft puede cambiarlo sin aviso,
//! y en ese caso devuelve `CatalogFormat` en vez de resultados a medias.

use scraper::{ElementRef, Html, Selector};

use crate::date;
use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub update_id: String,
    pub title: String,
    pub products: String,
    /// `AAAA-MM-DD`. Suele ir un día por detrás de la ficha.
    pub date: Option<String>,
    pub version: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    /// Del más nuevo al más antiguo.
    pub rows: Vec<Row>,
    /// Hay más páginas de resultados.
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub class: Option<String>,
    pub version: Option<String>,
    pub date: Option<String>,
    pub architectures: String,
    pub hardware_ids: Vec<String>,
}

fn selector(css: &str) -> Result<Selector> {
    Selector::parse(css).map_err(|_| Error::CatalogFormat)
}

/// Texto visible, con los espacios en blanco unificados.
fn text(element: ElementRef) -> String {
    let raw: String = element.text().collect();
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// El Catalog escribe "n/a" cuando no tiene el dato.
fn known(text: String) -> Option<String> {
    (!text.is_empty() && !text.eq_ignore_ascii_case("n/a")).then_some(text)
}

pub fn search_page(html: &str) -> Result<Page> {
    let doc = Html::parse_document(html);
    let exists = |css: &str| Ok(doc.select(&selector(css)?).next().is_some());
    if exists("#ctl00_catalogBody_noResultText")? {
        return Ok(Page::default());
    }
    if html.contains("Too many search requests") {
        return Err(Error::CatalogBusy);
    }
    let table = doc
        .select(&selector("#ctl00_catalogBody_updateMatches")?)
        .next()
        .ok_or(Error::CatalogFormat)?;

    let cell = selector("td")?;
    let size = selector(r#"span[id$="_originalSize"]"#)?;
    let mut rows = Vec::new();
    for row in table.select(&selector("tr")?) {
        // Las filas de datos son "<guid>_R<n>"; la cabecera es "headerRow".
        let Some((update_id, _)) = row.attr("id").and_then(|id| id.split_once("_R")) else {
            continue;
        };
        let cells: Vec<String> = row.select(&cell).map(text).collect();
        let [_, title, products, _, date, version, ..] = cells.as_slice() else {
            return Err(Error::CatalogFormat);
        };
        if !is_guid(update_id) || title.is_empty() {
            return Err(Error::CatalogFormat);
        }
        rows.push(Row {
            update_id: update_id.to_owned(),
            title: title.clone(),
            products: products.clone(),
            date: date::iso_from_us(date),
            version: known(version.clone()),
            size: row.select(&size).next().and_then(|s| text(s).parse().ok()),
        });
    }
    if rows.is_empty() {
        return Err(Error::CatalogFormat);
    }
    Ok(Page {
        rows,
        more: exists("#ctl00_catalogBody_nextPageLinkText")?,
    })
}

pub fn details_page(html: &str) -> Result<Details> {
    let doc = Html::parse_document(html);
    let first = |css: &str| -> Result<Option<String>> {
        Ok(doc.select(&selector(css)?).next().map(text).and_then(known))
    };
    let hardware_ids: Vec<String> = doc
        .select(&selector("#driverhwIDs > div")?)
        .map(text)
        .filter(|id| !id.is_empty())
        .collect();
    // Sin los IDs no se puede comprobar para qué dispositivo es.
    if hardware_ids.is_empty() {
        return Err(Error::CatalogFormat);
    }
    Ok(Details {
        model: first("#ScopedViewHandler_driverModel")?,
        provider: first("#ScopedViewHandler_driverProvider")?,
        class: first("#ScopedViewHandler_driverClass")?,
        version: first("#ScopedViewHandler_version")?,
        date: first("#ScopedViewHandler_versionDate")?
            .as_deref()
            .and_then(date::iso_from_us),
        architectures: first("#archDiv")?.ok_or(Error::CatalogFormat)?,
        hardware_ids,
    })
}

/// El ID acaba en una URL: solo se acepta un GUID.
fn is_guid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/catalog/",
                $name,
                ".html"
            ))
        };
    }

    #[test]
    fn lee_los_resultados() {
        let page = search_page(fixture!("search-mediatek")).unwrap();
        assert_eq!(page.rows.len(), 3);
        assert!(page.more);
        let row = &page.rows[0];
        assert_eq!(row.update_id, "7838f782-4087-40fe-9fd7-7486b23413d6");
        assert_eq!(row.title, "Mediatek Inc. MEDIA Driver Update (1.8.0.53)");
        assert!(row.products.contains("version 26H1 and later"));
        assert_eq!(row.date.as_deref(), Some("2026-09-08"));
        assert_eq!(row.version.as_deref(), Some("1.8.0.53"));
        assert_eq!(row.size, Some(163_677));
    }

    #[test]
    fn una_version_desconocida_no_es_un_error() {
        let page = search_page(fixture!("search-amd-hdaudio")).unwrap();
        assert_eq!(page.rows.len(), 3);
        assert_eq!(page.rows[1].version, None);
        assert_eq!(page.rows[1].date.as_deref(), Some("2019-02-18"));
    }

    #[test]
    fn sin_resultados_es_una_lista_vacia() {
        let page = search_page(fixture!("search-sin-resultados")).unwrap();
        assert_eq!(page, Page::default());
    }

    #[test]
    fn lee_la_ficha() {
        let details = details_page(fixture!("details-mediatek")).unwrap();
        assert_eq!(
            details.model.as_deref(),
            Some("MediaTek Bluetooth Audio Device")
        );
        assert_eq!(details.provider.as_deref(), Some("Mediatek Inc."));
        assert_eq!(details.version.as_deref(), Some("1.8.0.53"));
        assert_eq!(details.date.as_deref(), Some("2026-09-09"));
        assert!(details.architectures.contains("AMD64"));
        assert_eq!(details.hardware_ids, [r"swc\ven_0e8d&sid_0001"]);
    }

    #[test]
    fn reconoce_el_aviso_de_demasiadas_busquedas() {
        let html = "<body><span>Too many search requests. Please wait a few minutes and try again.</span></body>";
        assert!(matches!(search_page(html), Err(Error::CatalogBusy)));
    }

    #[test]
    fn un_html_distinto_es_un_error_y_no_una_lista_vacia() {
        for html in [
            "",
            "<html><body>Mantenimiento</body></html>",
            "<table><tr><td>",
        ] {
            assert!(matches!(search_page(html), Err(Error::CatalogFormat)));
            assert!(matches!(details_page(html), Err(Error::CatalogFormat)));
        }
        let full = fixture!("search-mediatek");
        let renamed = full.replace("ctl00_catalogBody_updateMatches", "otro");
        assert!(search_page(&renamed).is_err());
        let hostile = full.replace("7838f782-4087-40fe-9fd7-7486b23413d6_R0", "../../x_R0");
        assert!(search_page(&hostile).is_err());
    }
}
