fn main() {
    // La versión final pide administrador. En desarrollo no: las fases 1 a 3
    // solo leen, y así `tauri dev` funciona desde una terminal normal.
    let release = std::env::var("PROFILE").is_ok_and(|p| p == "release");
    let manifest = if release {
        include_str!("windows/release.manifest")
    } else {
        include_str!("windows/dev.manifest")
    };
    println!("cargo:rerun-if-changed=windows");

    // Declarar los comandos genera un permiso "allow-<comando>" para cada uno:
    // la interfaz solo puede invocar los de capabilities/default.json.
    let commands = &[
        "list_devices",
        "get_wu_status",
        "search_windows_update",
        "search_catalog",
        "compare_drivers",
        "set_theme",
        "window_ready",
        "window_minimize",
        "window_toggle_maximize",
        "window_is_maximized",
        "window_start_drag",
        "window_close",
    ];
    let attributes = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(manifest))
        .app_manifest(tauri_build::AppManifest::new().commands(commands));
    if let Err(err) = tauri_build::try_build(attributes) {
        panic!("tauri_build falló: {err:#}");
    }
}
