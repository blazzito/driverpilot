//! Convierte los bytes que devuelve SetupAPI. Lógica pura.

fn utf16(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect()
}

/// Todas las cadenas no vacías de un bloque separado por ceros.
pub fn string_list(bytes: &[u8]) -> Vec<String> {
    utf16(bytes)
        .split(|c| *c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

pub fn string(bytes: &[u8]) -> Option<String> {
    let units = utf16(bytes);
    let text = units.split(|c| *c == 0).next()?;
    let text = String::from_utf16_lossy(text).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

pub fn uint32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.first_chunk()?))
}

/// FILETIME (intervalos de 100 ns desde 1601, UTC) a `AAAA-MM-DD`. Windows
/// guarda la fecha de DriverVer como medianoche UTC: no se pasa a hora local,
/// o el día cambiaría.
pub fn filetime_date(bytes: &[u8]) -> Option<String> {
    const TICKS_PER_DAY: u64 = 864_000_000_000;
    const DAYS_1601_TO_1970: i64 = 134_774;

    let ticks = u64::from_le_bytes(*bytes.first_chunk()?);
    if ticks == 0 {
        return None;
    }
    let days = i64::try_from(ticks / TICKS_PER_DAY).ok()? - DAYS_1601_TO_1970;
    let (y, m, d) = civil_from_days(days);
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// Días desde 1970-01-01 a año, mes y día (algoritmo de Howard Hinnant).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    fn filetime(days_since_1970: i64) -> [u8; 8] {
        let days = u64::try_from(days_since_1970 + 134_774).unwrap();
        (days * 864_000_000_000).to_le_bytes()
    }

    #[test]
    fn lista_de_cadenas_conserva_el_orden() {
        let raw = bytes("PCI\\VEN_8086&DEV_15F3&REV_03\0PCI\\VEN_8086&DEV_15F3\0\0");
        assert_eq!(
            string_list(&raw),
            ["PCI\\VEN_8086&DEV_15F3&REV_03", "PCI\\VEN_8086&DEV_15F3"]
        );
        assert!(string_list(&bytes("\0\0")).is_empty());
    }

    #[test]
    fn cadena_hasta_el_cero_y_vacia_es_none() {
        assert_eq!(string(&bytes("Micrófono\0")).as_deref(), Some("Micrófono"));
        assert_eq!(string(&bytes(" \0")), None);
        assert_eq!(string(&[]), None);
    }

    #[test]
    fn fechas_conocidas() {
        assert_eq!(filetime_date(&filetime(0)).as_deref(), Some("1970-01-01"));
        // Bisiesto: 2024-02-29.
        assert_eq!(
            filetime_date(&filetime(19_782)).as_deref(),
            Some("2024-02-29")
        );
        // Fecha que Intel pone a propósito: 1968-07-18.
        assert_eq!(
            filetime_date(&filetime(-532)).as_deref(),
            Some("1968-07-18")
        );
    }

    #[test]
    fn datos_cortos_o_vacios_no_fallan() {
        assert_eq!(filetime_date(&[1, 2, 3]), None);
        assert_eq!(filetime_date(&[0; 8]), None);
        assert_eq!(uint32(&[1]), None);
    }
}
