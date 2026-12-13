//! Diagnóstico por consola: escribe los dispositivos en JSON. Solo lee.
//! `cargo run -p driverpilot-core --example probe`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let devices = driverpilot_core::devices::list_present()?;
    println!("{}", serde_json::to_string_pretty(&devices)?);
    Ok(())
}
