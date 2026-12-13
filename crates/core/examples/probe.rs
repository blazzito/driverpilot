//! Diagnóstico por consola, en JSON. Solo lee.
//! `cargo run -p driverpilot-core --example probe -- [devices|wu-status|wu-search|catalog [memoria.json]]`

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
    let json = match std::env::args().nth(1).as_deref() {
        None | Some("devices") => serde_json::to_string_pretty(&devices::list_present()?)?,
        Some("wu-status") => serde_json::to_string_pretty(&wu_service::status()?)?,
        Some("wu-search") => serde_json::to_string_pretty(&windows_update::search()?)?,
        Some("catalog") => {
            let devices = devices::list_present()?;
            let client = catalog::Client::new(std::env::args().nth(2).map(Into::into))?;
            let progress = |p: catalog::Progress| eprint!("\r{}/{} ", p.done, p.total);
            let result = catalog::search(&client, &devices, progress).await?;
            let proposals = matching::proposals(&devices, &result.offers);
            serde_json::to_string_pretty(&(result, proposals))?
        }
        Some(other) => return Err(format!("opción desconocida: {other}").into()),
    };
    println!("{json}");
    Ok(())
}
