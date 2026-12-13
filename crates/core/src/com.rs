//! Inicialización de COM.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetSecurityDescriptorDacl, GetSecurityDescriptorGroup, GetSecurityDescriptorOwner,
    InitializeSecurityDescriptor, PSECURITY_DESCRIPTOR, PSID, SECURITY_DESCRIPTOR,
    SetSecurityDescriptorDacl, SetSecurityDescriptorGroup, SetSecurityDescriptorOwner,
};
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoIncrementMTAUsage, CoInitializeEx, CoInitializeSecurity,
    CoUninitialize, EOAC_NONE, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IDENTIFY,
};
use windows::core::{BOOL, w};

/// COM abierto en este hilo hasta que se suelta. Debe ser lo primero en crearse
/// y lo último en soltarse.
pub struct Com;

impl Com {
    pub fn init() -> windows::core::Result<Self> {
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

/// Quién puede llamar a este proceso por COM: lo normal (el propio usuario,
/// SYSTEM y administradores) más LocalService y NetworkService. Microsoft lo
/// exige para crear puntos de restauración, porque esos servicios responden.
///
/// Solo se puede hacer una vez y antes que nada que use COM: llamar al empezar
/// `main`.
pub fn allow_system_services() -> windows::core::Result<()> {
    let mut relative = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `absolute` apunta dentro de `relative`; los dos viven durante la
    // llamada, que copia el contenido, y `relative` se libera una vez al final.
    unsafe {
        // Mantiene COM abierto en el proceso: lo de abajo dura hasta cerrarlo.
        CoIncrementMTAUsage()?;
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("O:BAG:BAD:(A;;1;;;PS)(A;;1;;;SY)(A;;1;;;BA)(A;;1;;;LS)(A;;1;;;NS)"),
            SDDL_REVISION_1,
            &mut relative,
            None,
        )?;
        let result = apply(relative);
        LocalFree(Some(HLOCAL(relative.0)));
        result
    }
}

/// COM pide el descriptor en forma absoluta, y Windows da la relativa.
///
/// # Safety
/// `relative` tiene que ser un descriptor válido, con propietario, grupo y DACL.
unsafe fn apply(relative: PSECURITY_DESCRIPTOR) -> windows::core::Result<()> {
    let mut storage = SECURITY_DESCRIPTOR::default();
    let absolute = PSECURITY_DESCRIPTOR((&raw mut storage).cast());
    let (mut owner, mut group) = (PSID::default(), PSID::default());
    let mut dacl = std::ptr::null_mut();
    let (mut present, mut defaulted) = (BOOL::default(), BOOL::default());
    // SAFETY: lo garantiza quien llama; `storage` vive hasta el final.
    unsafe {
        GetSecurityDescriptorOwner(relative, &mut owner, &mut defaulted)?;
        GetSecurityDescriptorGroup(relative, &mut group, &mut defaulted)?;
        GetSecurityDescriptorDacl(relative, &mut present, &mut dacl, &mut defaulted)?;
        // 1 es SECURITY_DESCRIPTOR_REVISION, la única que existe.
        InitializeSecurityDescriptor(absolute, 1)?;
        SetSecurityDescriptorOwner(absolute, Some(owner), false)?;
        SetSecurityDescriptorGroup(absolute, Some(group), false)?;
        SetSecurityDescriptorDacl(absolute, true, Some(dacl), false)?;
        CoInitializeSecurity(
            Some(absolute),
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IDENTIFY,
            None,
            EOAC_NONE,
            None,
        )
    }
}
