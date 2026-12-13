//! Estado de Windows Update, y su activación temporal si el usuario la acepta.

mod registry;
mod scm;
mod temporary;

pub use temporary::recover;
pub(crate) use temporary::{Enabled, enable as enable_temporarily};

use crate::date;
use crate::error::Result;
use crate::model::{StartType, WuState, WuStatus};

/// Lo leído del sistema, antes de interpretarlo.
struct Raw {
    start_type: StartType,
    running: bool,
    access_disabled: bool,
    drivers_excluded: bool,
    use_wsus: bool,
    wsus_server: Option<String>,
    paused_until: Option<String>,
}

/// Compilación de Windows, p. ej. 26100.
pub fn windows_build() -> Result<u32> {
    registry::windows_build()
}

/// No necesita permisos de administrador.
pub fn status() -> Result<WuStatus> {
    let (start_type, running) = scm::query("wuauserv")?;
    let status = evaluate(registry::read(start_type, running), &date::now_utc());
    tracing::info!(?status, "estado de Windows Update");
    Ok(status)
}

fn evaluate(raw: Raw, now: &str) -> WuStatus {
    // Las dos fechas son UTC con el mismo formato: se comparan como texto.
    // Una pausa vencida sigue en el registro, pero ya no cuenta.
    let paused_until = raw.paused_until.filter(|until| until.as_str() > now);
    let state = if raw.start_type == StartType::Disabled || raw.access_disabled {
        WuState::Disabled
    } else if paused_until.is_some() {
        WuState::Paused
    } else {
        WuState::Active
    };
    WuStatus {
        state,
        start_type: raw.start_type,
        running: raw.running,
        blocked_by_policy: raw.access_disabled,
        drivers_excluded: raw.drivers_excluded,
        // Sin `UseWUServer`, Windows ignora la dirección configurada.
        wsus_server: raw.wsus_server.filter(|_| raw.use_wsus),
        paused_until,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-13T15:00:00Z";

    fn raw() -> Raw {
        Raw {
            start_type: StartType::Manual,
            running: false,
            access_disabled: false,
            drivers_excluded: false,
            use_wsus: false,
            wsus_server: None,
            paused_until: None,
        }
    }

    #[test]
    fn manual_y_detenido_es_normal() {
        assert_eq!(evaluate(raw(), NOW).state, WuState::Active);
    }

    #[test]
    fn deshabilitado_gana_a_pausado() {
        let status = evaluate(
            Raw {
                start_type: StartType::Disabled,
                paused_until: Some("2027-01-01T00:00:00Z".into()),
                ..raw()
            },
            NOW,
        );
        assert_eq!(status.state, WuState::Disabled);
    }

    #[test]
    fn la_directiva_de_acceso_tambien_deshabilita() {
        let status = evaluate(
            Raw {
                access_disabled: true,
                ..raw()
            },
            NOW,
        );
        assert_eq!(status.state, WuState::Disabled);
        assert!(status.blocked_by_policy);
    }

    #[test]
    fn una_pausa_vencida_no_cuenta() {
        let pause = |until: &str| {
            evaluate(
                Raw {
                    paused_until: Some(until.into()),
                    ..raw()
                },
                NOW,
            )
        };
        assert_eq!(pause("2026-12-20T08:00:00Z").state, WuState::Paused);
        let expired = pause("2026-12-13T14:59:59Z");
        assert_eq!(expired.state, WuState::Active);
        assert_eq!(expired.paused_until, None);
    }

    #[test]
    fn wsus_solo_si_esta_activado() {
        let wsus = |use_wsus| {
            let server = Some("http://wsus.local:8530".into());
            evaluate(
                Raw {
                    use_wsus,
                    wsus_server: server,
                    ..raw()
                },
                NOW,
            )
            .wsus_server
        };
        assert!(wsus(true).is_some());
        assert_eq!(wsus(false), None);
    }
}
