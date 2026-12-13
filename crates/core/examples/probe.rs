//! Diagnóstico por consola, en JSON. Solo lee.
//! `cargo run -p driverpilot-core --example probe -- [devices|wu-status|wu-search]`

use driverpilot_core::{devices, sources::windows_update, wu_service};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = match std::env::args().nth(1).as_deref() {
        None | Some("devices") => serde_json::to_string_pretty(&devices::list_present()?)?,
        Some("wu-status") => serde_json::to_string_pretty(&wu_service::status()?)?,
        Some("wu-search") => serde_json::to_string_pretty(&windows_update::search()?)?,
        Some(other) => return Err(format!("opción desconocida: {other}").into()),
    };
    println!("{json}");
    Ok(())
}
