//! Directivas y pausa de Windows Update en el registro.

use windows_registry::{Key, LOCAL_MACHINE};

use super::Raw;
use crate::error::{Error, Result};
use crate::model::StartType;

const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const POLICY_AU: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
const UX: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";

pub fn windows_build() -> Result<u32> {
    LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuild"))
        .ok()
        .and_then(|build| build.parse().ok())
        .ok_or(Error::WindowsBuild)
}

/// Una directiva impide usar Windows Update.
pub fn is_blocked() -> bool {
    LOCAL_MACHINE
        .open(POLICY)
        .and_then(|key| key.get_u32("DisableWindowsUpdateAccess"))
        == Ok(1)
}

/// Que falte una clave o un valor es lo normal: significa "sin configurar".
pub fn read(start_type: StartType, running: bool) -> Raw {
    let open = |path: &str| LOCAL_MACHINE.open(path).ok();
    let flag =
        |key: &Option<Key>, name: &str| key.as_ref().and_then(|k| k.get_u32(name).ok()) == Some(1);
    let text = |key: &Option<Key>, name: &str| {
        key.as_ref()
            .and_then(|k| k.get_string(name).ok())
            .filter(|s| !s.is_empty())
    };

    let policy = open(POLICY);
    Raw {
        start_type,
        running,
        access_disabled: flag(&policy, "DisableWindowsUpdateAccess"),
        drivers_excluded: flag(&policy, "ExcludeWUDriversInQualityUpdate"),
        use_wsus: flag(&open(POLICY_AU), "UseWUServer"),
        wsus_server: text(&policy, "WUServer"),
        paused_until: text(&open(UX), "PauseUpdatesExpiryTime"),
    }
}
