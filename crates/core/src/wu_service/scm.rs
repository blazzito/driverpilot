//! Administrador de control de servicios (SCM), solo lectura.

use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfigW,
    QueryServiceStatus, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_AUTO_START, SERVICE_DEMAND_START,
    SERVICE_DISABLED, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
};
use windows::core::{HSTRING, PCWSTR};

use crate::error::{Error, Result};
use crate::model::StartType;

struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y solo se cierra aquí.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

/// Tipo de inicio de un servicio y si se está ejecutando.
pub fn query(name: &str) -> Result<(StartType, bool)> {
    read(name).map_err(Error::WuStatus)
}

fn read(name: &str) -> windows::core::Result<(StartType, bool)> {
    let name = HSTRING::from(name);
    // SAFETY: las cadenas viven durante las llamadas y los identificadores
    // pasan a ser de `Handle`.
    let (_manager, service) = unsafe {
        let manager = Handle(OpenSCManagerW(
            PCWSTR::null(),
            PCWSTR::null(),
            SC_MANAGER_CONNECT,
        )?);
        let access = SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS;
        let service = Handle(OpenServiceW(manager.0, &name, access)?);
        (manager, service)
    };

    // 8 KiB es el máximo que documenta QueryServiceConfigW. `u64` da la
    // alineación que pide la estructura.
    let mut buffer = vec![0u64; 1024];
    let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    let mut needed = 0;
    let mut status = SERVICE_STATUS::default();
    // SAFETY: el búfer está alineado, mide lo indicado y sigue vivo al leer.
    let start = unsafe {
        QueryServiceConfigW(service.0, Some(config), 8 * 1024, &mut needed)?;
        QueryServiceStatus(service.0, &mut status)?;
        (*config).dwStartType
    };

    let start = match start {
        SERVICE_AUTO_START => StartType::Automatic,
        SERVICE_DEMAND_START => StartType::Manual,
        SERVICE_DISABLED => StartType::Disabled,
        _ => StartType::Other,
    };
    Ok((start, status.dwCurrentState == SERVICE_RUNNING))
}
