//! Fechas como texto `AAAA-MM-DD`: se ordenan como texto y no dependen de la
//! zona horaria ni de la configuración regional.

use std::time::{SystemTime, UNIX_EPOCH};

/// Días desde 1970-01-01 a `AAAA-MM-DD` (algoritmo de Howard Hinnant).
pub fn iso_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Fecha de automatización OLE (días desde 1899-12-30), la que usa COM.
pub fn iso_from_ole(value: f64) -> Option<String> {
    const DAYS_1899_TO_1970: i64 = 25_569;
    // 0 es "sin fecha"; el límite alto es el año 9999.
    (value.is_finite() && value > 0.0 && value < 2_958_466.0)
        .then(|| iso_from_days(value.floor() as i64 - DAYS_1899_TO_1970))
}

/// Ahora, en UTC: `AAAA-MM-DDTHH:MM:SSZ`.
pub fn now_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let (days, rest) = (secs / 86_400, secs % 86_400);
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        iso_from_days(days),
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas_ole() {
        assert_eq!(iso_from_ole(25_569.0).as_deref(), Some("1970-01-01"));
        assert_eq!(iso_from_ole(45_351.75).as_deref(), Some("2024-02-29"));
        assert_eq!(iso_from_ole(0.0), None);
        assert_eq!(iso_from_ole(f64::NAN), None);
    }
}
