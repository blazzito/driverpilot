//! Administrador de control de servicios (SCM).

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_INVALID_PARAMETER, ERROR_TIMEOUT};
use windows::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, ControlService, ENUM_SERVICE_TYPE, OpenSCManagerW,
    OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfigW, QueryServiceStatus, SC_HANDLE,
    SC_MANAGER_CONNECT, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG, SERVICE_CONTROL_STOP,
    SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED,
};
use windows::core::{HSTRING, PCWSTR};

use crate::error::{Error, Result};
use crate::model::StartType;

/// Cuánto se espera a que un servicio se detenga.
const STOP_TIMEOUT: Duration = Duration::from_secs(60);

struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y solo se cierra aquí.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

/// El servicio sigue siendo válido aunque se cierre el administrador.
fn open(name: &str, access: u32) -> windows::core::Result<Handle> {
    let name = HSTRING::from(name);
    // SAFETY: la cadena vive durante las llamadas y los identificadores pasan a
    // ser de `Handle`.
    unsafe {
        let manager = Handle(OpenSCManagerW(
            PCWSTR::null(),
            PCWSTR::null(),
            SC_MANAGER_CONNECT,
        )?);
        OpenServiceW(manager.0, &name, access).map(Handle)
    }
}

/// Tipo de inicio de un servicio y si se está ejecutando.
pub fn query(name: &str) -> Result<(StartType, bool)> {
    read(name).map_err(Error::WuStatus)
}

fn read(name: &str) -> windows::core::Result<(StartType, bool)> {
    let service = open(name, SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS)?;
    // 8 KiB es el máximo que documenta QueryServiceConfigW. `u64` da la
    // alineación que pide la estructura.
    let mut buffer = vec![0u64; 1024];
    let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    let mut needed = 0;
    // SAFETY: el búfer está alineado, mide lo indicado y sigue vivo al leer.
    let start = unsafe {
        QueryServiceConfigW(service.0, Some(config), 8 * 1024, &mut needed)?;
        (*config).dwStartType
    };
    let start = match start {
        SERVICE_AUTO_START => StartType::Automatic,
        SERVICE_DEMAND_START => StartType::Manual,
        SERVICE_DISABLED => StartType::Disabled,
        _ => StartType::Other,
    };
    Ok((start, status(&service)?.dwCurrentState == SERVICE_RUNNING))
}

fn status(service: &Handle) -> windows::core::Result<SERVICE_STATUS> {
    let mut status = SERVICE_STATUS::default();
    // SAFETY: el identificador es válido y `status` vive durante la llamada.
    unsafe { QueryServiceStatus(service.0, &mut status) }?;
    Ok(status)
}

/// Cambia solo el tipo de inicio y comprueba que quedó.
pub fn set_start_type(name: &str, start: StartType) -> windows::core::Result<()> {
    let value = match start {
        StartType::Automatic => SERVICE_AUTO_START,
        StartType::Manual => SERVICE_DEMAND_START,
        StartType::Disabled => SERVICE_DISABLED,
        StartType::Other => return Err(ERROR_INVALID_PARAMETER.into()),
    };
    let service = open(name, SERVICE_CHANGE_CONFIG)?;
    // SAFETY: el identificador es válido; `SERVICE_NO_CHANGE` y los punteros
    // nulos dejan lo demás como está.
    unsafe {
        ChangeServiceConfigW(
            service.0,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            value,
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
    }?;
    if read(name)?.0 == start {
        Ok(())
    } else {
        Err(ERROR_TIMEOUT.into())
    }
}

/// Detiene el servicio y espera a que termine. Si ya lo estaba, no hace nada.
pub fn stop(name: &str) -> windows::core::Result<()> {
    let service = open(name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let deadline = Instant::now() + STOP_TIMEOUT;
    while status(&service)?.dwCurrentState != SERVICE_STOPPED {
        let mut current = SERVICE_STATUS::default();
        // Se repite: mientras arranca o está ocupado no acepta la orden.
        // SAFETY: el identificador es válido y `current` vive en la llamada.
        let _ = unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut current) };
        if Instant::now() > deadline {
            return Err(ERROR_TIMEOUT.into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}
