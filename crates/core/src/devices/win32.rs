//! Llamadas a SetupAPI y CfgMgr32. Todo el `unsafe` de `devices` vive aquí.

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DEVNODE_STATUS_FLAGS, CM_Get_DevNode_Status, CM_PROB, CR_SUCCESS, DIGCF_ALLCLASSES,
    DIGCF_PRESENT, DN_HAS_PROBLEM, HDEVINFO, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::{
    DEVPROPKEY, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, ERROR_NOT_FOUND,
};
use windows::core::PCWSTR;

use super::{classify, decode};
use crate::error::{Error, Result};
use crate::model::{Device, InstalledDriver};

/// Conjunto de dispositivos de SetupAPI; se libera solo.
struct DeviceSet(HDEVINFO);

impl Drop for DeviceSet {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y solo se libera aquí.
        if let Err(e) = unsafe { SetupDiDestroyDeviceInfoList(self.0) } {
            tracing::warn!("no se pudo liberar la lista de dispositivos: {e}");
        }
    }
}

pub fn enumerate() -> Result<Vec<Device>> {
    // SAFETY: sin punteros de entrada; el resultado pasa a ser de `DeviceSet`.
    let set = unsafe {
        SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_ALLCLASSES)
    }
    .map(DeviceSet)
    .map_err(Error::EnumerateDevices)?;

    let mut devices = Vec::new();
    for index in 0.. {
        let mut info = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` vive toda la llamada y lleva su tamaño.
        match unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) } {
            Ok(()) => devices.push(read(&set, &info)),
            Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => break,
            Err(e) => return Err(Error::EnumerateDevices(e)),
        }
    }
    Ok(devices)
}

fn read(set: &DeviceSet, info: &SP_DEVINFO_DATA) -> Device {
    let props = Props { set, info };
    let instance_id = props.string(&DEVPKEY_Device_InstanceId).unwrap_or_default();
    let class = props.string(&DEVPKEY_Device_Class);
    let enumerator = props.string(&DEVPKEY_Device_EnumeratorName);
    let physical = classify::is_physical(enumerator.as_deref());

    Device {
        name: props
            .string(&DEVPKEY_Device_FriendlyName)
            .or_else(|| props.string(&DEVPKEY_Device_DeviceDesc))
            .or_else(|| props.string(&DEVPKEY_NAME))
            .unwrap_or_else(|| instance_id.clone()),
        category: classify::category(class.as_deref(), physical),
        class,
        manufacturer: props.string(&DEVPKEY_Device_Manufacturer),
        enumerator,
        physical,
        hardware_ids: props.list(&DEVPKEY_Device_HardwareIds),
        compatible_ids: props.list(&DEVPKEY_Device_CompatibleIds),
        driver: driver(&props),
        problem: problem(info.DevInst, &instance_id),
        instance_id,
    }
}

fn driver(props: &Props) -> Option<InstalledDriver> {
    let driver = InstalledDriver {
        provider: props.string(&DEVPKEY_Device_DriverProvider),
        version: props.string(&DEVPKEY_Device_DriverVersion),
        date: props
            .get(&DEVPKEY_Device_DriverDate, DEVPROP_TYPE_FILETIME)
            .and_then(|b| decode::filetime_date(&b)),
        inf_name: props.string(&DEVPKEY_Device_DriverInfPath),
        matching_id: props.string(&DEVPKEY_Device_MatchingDeviceId),
        rank: props
            .get(&DEVPKEY_Device_DriverRank, DEVPROP_TYPE_UINT32)
            .and_then(|b| decode::uint32(&b)),
    };
    // Sin .inf ni versión no hay driver instalado.
    (driver.inf_name.is_some() || driver.version.is_some()).then_some(driver)
}

fn problem(devinst: u32, instance_id: &str) -> Option<u32> {
    let mut status = CM_DEVNODE_STATUS_FLAGS::default();
    let mut code = CM_PROB::default();
    // SAFETY: los dos punteros son a variables locales vivas.
    let result = unsafe { CM_Get_DevNode_Status(&mut status, &mut code, devinst, 0) };
    if result != CR_SUCCESS {
        tracing::warn!(instance_id, code = result.0, "sin estado del dispositivo");
        return None;
    }
    (status.0 & DN_HAS_PROBLEM.0 != 0).then_some(code.0)
}

/// Propiedades de un dispositivo.
struct Props<'a> {
    set: &'a DeviceSet,
    info: &'a SP_DEVINFO_DATA,
}

impl Props<'_> {
    fn string(&self, key: &DEVPROPKEY) -> Option<String> {
        self.get(key, DEVPROP_TYPE_STRING)
            .and_then(|b| decode::string(&b))
    }

    fn list(&self, key: &DEVPROPKEY) -> Vec<String> {
        self.get(key, DEVPROP_TYPE_STRING_LIST)
            .map(|b| decode::string_list(&b))
            .unwrap_or_default()
    }

    /// Bytes de la propiedad, o `None` si no existe o es de otro tipo. Que
    /// falte una propiedad es normal y no invalida el dispositivo.
    fn get(&self, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<Vec<u8>> {
        let mut buffer = vec![0u8; 512];
        // El tamaño puede cambiar entre llamadas: unos pocos intentos.
        for _ in 0..3 {
            let mut kind = DEVPROPTYPE::default();
            let mut needed = 0u32;
            // SAFETY: `buffer` lleva su longitud y los demás punteros son a
            // variables locales vivas.
            let result = unsafe {
                SetupDiGetDevicePropertyW(
                    self.set.0,
                    self.info,
                    key,
                    &mut kind,
                    Some(&mut buffer),
                    Some(&mut needed),
                    0,
                )
            };
            match result {
                Ok(()) if kind == expected => {
                    buffer.truncate(needed as usize);
                    return Some(buffer);
                }
                Ok(()) => return None,
                Err(e) if e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => {
                    buffer.resize(needed as usize, 0);
                }
                Err(e) => {
                    if e.code() != ERROR_NOT_FOUND.to_hresult() {
                        tracing::debug!("propiedad ilegible: {e}");
                    }
                    return None;
                }
            }
        }
        None
    }
}
