//! Diagnóstico por consola, en JSON.
//! `cargo run -p driverpilot-core --example probe -- <opción>`
//!
//! Solo leen: `devices`, `wu-status`, `wu-search`, `catalog [memoria.json]`,
//! `check <carpeta> [memoria.json]` (descarga y comprueba), `revert-check`, `restore-status`, `backup-estimate`, `backups`.
//! Cambian el sistema y piden administrador: `restore-create`, `backup-create`,
//! `backup-delete <id>`.

use driverpilot_core::installer::{self, Item};
use driverpilot_core::model::Verdict;
use driverpilot_core::safety::{backup, exclusions::Exclusions, restore};
use driverpilot_core::sources::{catalog, windows_update};
use driverpilot_core::{devices, matching, wu_service};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Con `PROBE_LOG` muestra qué hace, por la salida de errores.
    if std::env::var_os("PROBE_LOG").is_some() {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_writer(std::io::stderr)
            .with_ansi(false)
            .init();
    }
    driverpilot_core::com::allow_system_services()?;
    let json = match std::env::args().nth(1).as_deref() {
        None | Some("devices") => serde_json::to_string_pretty(&devices::list_present()?)?,
        Some("wu-status") => serde_json::to_string_pretty(&wu_service::status()?)?,
        Some("wu-search") => serde_json::to_string_pretty(&windows_update::search(false)?)?,
        Some("catalog") => {
            let devices = devices::list_present()?;
            let client = catalog::Client::new(std::env::args().nth(2).map(Into::into))?;
            let progress = |p: catalog::Progress| eprint!("\r{}/{} ", p.done, p.total);
            let result = catalog::search(&client, &devices, progress).await?;
            let proposals = matching::proposals(&devices, &result.offers, &Exclusions::default());
            serde_json::to_string_pretty(&(result, proposals))?
        }
        Some("check") => {
            let dir = std::env::args().nth(2).ok_or("falta la carpeta")?;
            let present = devices::list_present()?;
            let client = catalog::Client::new(std::env::args().nth(3).map(Into::into))?;
            let found = catalog::search(&client, &present, |_| {}).await?;
            let items = matching::proposals(&present, &found.offers, &Exclusions::default())
                .into_iter()
                .filter(|p| p.verdict == Verdict::Recommended && p.excluded.is_none())
                .map(|p| Item {
                    offer: p.offer,
                    device_ids: p.device_ids,
                })
                .collect();
            let lines: Vec<_> = installer::check(&client, items, dir.as_ref())
                .await?
                .into_iter()
                .map(|(title, result)| format!("{title}: {result:#?}"))
                .collect();
            lines.join("\n")
        }
        Some("revert-check") => installer::history::list()?
            .iter()
            .map(|e| format!("{}: {:?}", e.title, installer::revert::check(e)))
            .collect::<Vec<_>>()
            .join("\n"),
        Some("restore-status") => serde_json::to_string_pretty(&restore::status())?,
        Some("restore-create") => {
            serde_json::to_string_pretty(&restore::create("DriverPilot: prueba")?)?
        }
        Some("backup-estimate") => {
            serde_json::to_string_pretty(&backup::estimate(&devices::list_present()?))?
        }
        Some("backup-create") => {
            let progress = |done, total| eprint!("\r{done}/{total} ");
            serde_json::to_string_pretty(&backup::create(&devices::list_present()?, progress)?)?
        }
        Some("backups") => serde_json::to_string_pretty(&backup::list()?)?,
        Some("backup-delete") => {
            backup::delete(&std::env::args().nth(2).ok_or("falta el id")?)?;
            "borrado".into()
        }
        Some(other) => return Err(format!("opción desconocida: {other}").into()),
    };
    println!("{json}");
    Ok(())
}
