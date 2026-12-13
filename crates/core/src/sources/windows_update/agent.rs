//! Windows Update Agent por COM. Todo el `unsafe` de esta fuente vive aquí.

use windows::Win32::Foundation::{DECIMAL, VARIANT_TRUE};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::UpdateAgent::{
    IUpdate, IUpdate3, IUpdateSession, IWindowsDriverUpdate, IWindowsDriverUpdate4, UpdateSession,
    orcSucceeded, orcSucceededWithErrors,
};
use windows::core::{BSTR, Interface};

use crate::date;
use crate::error::{Error, Result};
use crate::model::{DriverOffer, Source, WuSearchResult};

/// Solo drivers pendientes: nunca otras actualizaciones de Windows.
const CRITERIA: &str = "IsInstalled=0 and IsHidden=0 and Type='Driver'";

/// COM inicializado en este hilo; se cierra al soltarse.
struct Com;

impl Com {
    fn init() -> windows::core::Result<Self> {
        // SAFETY: cada inicialización correcta se empareja con `Drop`.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: empareja la inicialización de `init`, en el mismo hilo.
        unsafe { CoUninitialize() };
    }
}

pub fn search() -> Result<WuSearchResult> {
    // Primero en crearse y último en soltarse: los objetos COM de `run` ya no
    // existen al cerrar COM.
    let _com = Com::init().map_err(Error::WuSearch)?;
    run()
}

fn run() -> Result<WuSearchResult> {
    let wu = Error::WuSearch;
    // SAFETY: COM está inicializado y todas las interfaces viven en el hilo.
    unsafe {
        let session: IUpdateSession =
            CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER).map_err(wu)?;
        session
            .SetClientApplicationID(&BSTR::from("DriverPilot"))
            .map_err(wu)?;
        let searcher = session.CreateUpdateSearcher().map_err(wu)?;
        let result = searcher.Search(&BSTR::from(CRITERIA)).map_err(wu)?;

        let code = result.ResultCode().map_err(wu)?;
        if code != orcSucceeded && code != orcSucceededWithErrors {
            return Err(Error::WuSearchResult(code.0));
        }

        let updates = result.Updates().map_err(wu)?;
        let mut partial = code == orcSucceededWithErrors;
        let mut offers = Vec::new();
        for index in 0..updates.Count().map_err(wu)? {
            // Uno ilegible no debe ocultar los demás.
            match updates.get_Item(index).and_then(|u| offer(&u)) {
                Ok(offer) => offers.push(offer),
                Err(e) => {
                    tracing::warn!(index, "actualización ilegible: {e}");
                    partial = true;
                }
            }
        }
        Ok(WuSearchResult { offers, partial })
    }
}

/// SAFETY: llamar con COM inicializado en este hilo.
unsafe fn offer(update: &IUpdate) -> windows::core::Result<DriverOffer> {
    unsafe {
        // Falla si no es un driver: así nunca se cuela otra actualización.
        let driver: IWindowsDriverUpdate = update.cast()?;
        let identity = update.Identity()?;
        Ok(DriverOffer {
            source: Source::WindowsUpdate,
            update_id: identity.UpdateID()?.to_string(),
            revision: identity.RevisionNumber()?,
            title: update.Title()?.to_string(),
            model: text(driver.DriverModel()),
            provider: text(driver.DriverProvider()),
            class: text(driver.DriverClass()),
            date: driver.DriverVerDate().ok().and_then(date::iso_from_ole),
            size: update.MaxDownloadSize().ok().and_then(|d| whole(&d)),
            optional: update
                .cast::<IUpdate3>()
                .and_then(|u| u.BrowseOnly())
                .is_ok_and(|b| b == VARIANT_TRUE),
            hardware_ids: hardware_ids(&driver),
            version: None,
            device_ids: Vec::new(),
        })
    }
}

/// Una actualización puede servir para varios dispositivos; las versiones
/// antiguas de la interfaz solo dan el primero.
unsafe fn hardware_ids(driver: &IWindowsDriverUpdate) -> Vec<String> {
    let mut ids = Vec::new();
    let mut add = |id: Option<String>| {
        if let Some(id) = id
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    };
    unsafe {
        add(text(driver.DriverHardwareID()));
        if let Ok(entries) = driver
            .cast::<IWindowsDriverUpdate4>()
            .and_then(|d| d.WindowsDriverUpdateEntries())
        {
            for index in 0..entries.Count().unwrap_or(0) {
                add(entries
                    .get_Item(index)
                    .ok()
                    .and_then(|e| text(e.DriverHardwareID())));
            }
        }
    }
    ids
}

fn text(value: windows::core::Result<BSTR>) -> Option<String> {
    value
        .ok()
        .map(|b| b.to_string().trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Un DECIMAL entero y positivo que cabe en 64 bits.
fn whole(value: &DECIMAL) -> Option<u64> {
    // SAFETY: todas las variantes de estas uniones son enteros.
    let (scale_and_sign, low) = unsafe { (value.Anonymous1.signscale, value.Anonymous2.Lo64) };
    (scale_and_sign == 0 && value.Hi32 == 0).then_some(low)
}
