//! Instala una sola actualización de Windows Update, si es un driver.

use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::UpdateAgent::{
    IUpdateCollection, IUpdateSession, IWindowsDriverUpdate, OperationResultCode, UpdateCollection,
    UpdateSession, orcSucceeded,
};
use windows::core::{BSTR, Interface};

use crate::com::Com;
use crate::error::{Error, Result};
use crate::sources::catalog::is_update_id;

/// Devuelve si hace falta reiniciar.
pub fn install(update_id: &str, revision: i32) -> Result<bool> {
    // Va dentro del texto de la búsqueda.
    if !is_update_id(update_id) {
        return Err(Error::NotApplicable);
    }
    let _com = Com::init().map_err(Error::WuInstall)?;
    run(update_id, revision)
}

fn run(update_id: &str, revision: i32) -> Result<bool> {
    let wu = Error::WuInstall;
    // SAFETY: COM está inicializado y todas las interfaces viven en el hilo.
    unsafe {
        let session: IUpdateSession =
            CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER).map_err(wu)?;
        session
            .SetClientApplicationID(&BSTR::from("DriverPilot"))
            .map_err(wu)?;
        let searcher = session.CreateUpdateSearcher().map_err(wu)?;
        // Se busca de nuevo por su identificador exacto. Sigue siendo
        // obligatorio que esté pendiente y que sea un driver.
        let criteria = format!(
            "UpdateID='{update_id}' and RevisionNumber={revision} and IsInstalled=0 and Type='Driver'"
        );
        let found = searcher
            .Search(&BSTR::from(criteria))
            .map_err(wu)?
            .Updates()
            .map_err(wu)?;
        if found.Count().map_err(wu)? != 1 {
            return Err(Error::NotApplicable);
        }
        let update = found.get_Item(0).map_err(wu)?;
        // Falla si no es un driver.
        update.cast::<IWindowsDriverUpdate>().map_err(wu)?;
        // Aceptar una licencia le toca al usuario, en Windows Update.
        if update.EulaAccepted().map_err(wu)? == VARIANT_FALSE {
            return Err(Error::WuLicense);
        }

        let only: IUpdateCollection =
            CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER).map_err(wu)?;
        only.Add(&update).map_err(wu)?;

        if update.IsDownloaded().map_err(wu)? == VARIANT_FALSE {
            let downloader = session.CreateUpdateDownloader().map_err(wu)?;
            downloader.SetUpdates(&only).map_err(wu)?;
            check(
                downloader
                    .Download()
                    .and_then(|r| r.ResultCode())
                    .map_err(wu)?,
            )?;
        }

        let installer = session.CreateUpdateInstaller().map_err(wu)?;
        if installer.IsBusy().map_err(wu)? == VARIANT_TRUE {
            return Err(Error::WuBusy);
        }
        installer.SetUpdates(&only).map_err(wu)?;
        let result = installer.Install().map_err(wu)?;
        check(result.ResultCode().map_err(wu)?)?;
        Ok(result.RebootRequired().map_err(wu)? == VARIANT_TRUE)
    }
}

/// Con una sola actualización, "terminó con errores" es que falló.
fn check(code: OperationResultCode) -> Result<()> {
    if code == orcSucceeded {
        Ok(())
    } else {
        Err(Error::WuInstallResult(code.0))
    }
}
