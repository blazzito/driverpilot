//! Para qué versiones de Windows sirve una ficha. Lógica pura.

/// Primera compilación de cada versión de Windows 10 y 11. Se compara por
/// compilación porque el nombre engaña: 26H1 (28000) es posterior a 26H2
/// (26300), y sus drivers no son para 26H2.
const BUILDS: &[(u8, &str, u32)] = &[
    (10, "1507", 10_240),
    (10, "1511", 10_586),
    (10, "1607", 14_393),
    (10, "anniversary", 14_393),
    (10, "1703", 15_063),
    (10, "fall creators", 16_299),
    (10, "creators", 15_063),
    (10, "1709", 16_299),
    (10, "april 2018", 17_134),
    (10, "1803", 17_134),
    (10, "october 2018", 17_763),
    (10, "1809", 17_763),
    (10, "1903", 18_362),
    (10, "1909", 18_363),
    (10, "vibranium", 19_041),
    (10, "2004", 19_041),
    (10, "20h2", 19_042),
    (10, "21h1", 19_043),
    (10, "21h2", 19_044),
    (10, "22h2", 19_045),
    (11, "21h2", 22_000),
    (11, "22h2", 22_621),
    (11, "23h2", 22_631),
    (11, "24h2", 26_100),
    (11, "25h2", 26_200),
    (11, "26h2", 26_300),
    (11, "26h1", 28_000),
];

/// `products` es la lista tal como la escribe el Catalog, p. ej. "Windows 11
/// Client, version 24H2 and later, Servicing Drivers, Windows 10, Vibranium
/// and later, Servicing Drivers".
pub fn applies_to(products: &str, build: u32) -> bool {
    // Las comas no separan productos: cada uno empieza por "Windows".
    products
        .to_ascii_lowercase()
        .split("windows ")
        .filter_map(minimum_build)
        .any(|minimum| minimum <= build)
}

/// Solo productos "y posteriores" de Windows 10 y 11. Una versión que no se
/// reconoce no se da por buena.
fn minimum_build(product: &str) -> Option<u32> {
    let major = match product.get(..2)? {
        "10" => 10,
        "11" => 11,
        _ => return None,
    };
    if !product.contains("later") || product.contains("server") {
        return None;
    }
    if let Some((_, _, build)) = BUILDS
        .iter()
        .find(|(m, name, _)| *m == major && product.contains(name))
    {
        return Some(*build);
    }
    let names_version = product.contains("version") || product.contains("update and later");
    match (names_version, major) {
        (true, _) => {
            tracing::debug!(product, "versión de Windows desconocida");
            None
        }
        (false, 10) => Some(10_240),
        (false, _) => Some(22_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W11_25H2: &str = "Windows 11 Client, version 25H2 and later, Servicing Drivers, Windows 11 Client, version 25H2 and later, Upgrade & Servicing Drivers";

    #[test]
    fn compara_por_compilacion() {
        assert!(applies_to(W11_25H2, 26_300));
        assert!(!applies_to(W11_25H2, 26_100));
        // 26H1 es posterior a 26H2, pese al nombre.
        let h1 = "Windows 11 Client, version 26H1 and later, Servicing Drivers";
        assert!(!applies_to(h1, 26_300));
        assert!(applies_to(h1, 28_000));
    }

    #[test]
    fn windows_10_y_posteriores_incluye_windows_11() {
        let vibranium = "Windows 10, Vibranium and later, Servicing Drivers";
        assert!(applies_to(vibranium, 26_300));
        assert!(!applies_to(vibranium, 18_363));
        assert!(applies_to("Windows 10 and later drivers", 19_045));
    }

    #[test]
    fn basta_con_un_producto_de_la_lista() {
        let both = "Windows 11 Client, version 26H1 and later, Servicing Drivers, Windows 10, version 1809 and later, Servicing Drivers";
        assert!(applies_to(both, 22_631));
    }

    #[test]
    fn descarta_otros_productos_y_lo_desconocido() {
        for other in [
            "Windows 7",
            "Windows 8.1 and later drivers",
            "Windows Server 2022 and later, Servicing Drivers",
            "Windows 10",
            "Windows 11 Client, version 29H2 and later, Servicing Drivers",
            "",
        ] {
            assert!(!applies_to(other, 26_300), "{other}");
        }
    }
}
