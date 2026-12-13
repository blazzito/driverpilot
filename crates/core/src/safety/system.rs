//! Permisos del proceso y programas de Windows que usa la app.

use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentProcess, OpenProcessToken};

use crate::error::{Error, Result};

/// Si la app se ejecuta como administrador. Ante la duda, no.
pub fn is_elevated() -> bool {
    let mut token = HANDLE::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    // SAFETY: `elevation` mide lo indicado y el token se cierra una sola vez.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let read = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        read.is_ok() && elevation.TokenIsElevated != 0
    }
}

/// Un programa de `System32`, con su ruta completa: la app es administradora y
/// no debe ejecutar otro con el mismo nombre que aparezca antes en el PATH.
fn system_program(name: &str) -> Result<Command> {
    let mut buffer = [0u16; 260];
    // SAFETY: el búfer sigue vivo y la función conoce su longitud.
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    let dir = buffer
        .get(..length)
        .filter(|dir| !dir.is_empty())
        .ok_or_else(|| Error::Windows(windows::core::Error::from_thread()))?;
    Ok(Command::new(
        PathBuf::from(String::from_utf16_lossy(dir)).join(name),
    ))
}

/// Abre la ventana de Windows donde se activa Protección del sistema. La app no
/// la activa por su cuenta: reserva espacio en disco y lo decide el usuario.
pub fn open_system_protection() -> Result<()> {
    if !is_elevated() {
        return Err(Error::NeedsAdmin);
    }
    system_program("SystemPropertiesProtection.exe")?
        .spawn()
        .map(drop)
        .map_err(|e| Error::io("abrir Protección del sistema", e))
}

/// Reinicia Windows. Sin forzar: una aplicación con cambios sin guardar puede
/// detenerlo.
pub fn restart() -> Result<()> {
    if super::in_progress() {
        return Err(Error::Busy);
    }
    tracing::info!("reinicio pedido por el usuario");
    match run(
        "shutdown.exe",
        &["/r".as_ref(), "/t".as_ref(), "0".as_ref()],
    )? {
        0 => Ok(()),
        code => Err(Error::Restart(code)),
    }
}

/// Ejecuta un programa de `System32` sin ventana y devuelve su código de
/// salida. Sus mensajes salen en el idioma de Windows: no se interpretan.
pub fn run(program: &str, args: &[&OsStr]) -> Result<i32> {
    let output = system_program(program)?
        .args(args)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|e| Error::io("ejecutar una herramienta de Windows", e))?;
    let code = output.status.code().unwrap_or(-1);
    if code != 0 {
        tracing::error!(
            program,
            code,
            ?args,
            "{}",
            String::from_utf8_lossy(&output.stdout).trim()
        );
    }
    Ok(code)
}

/// Como `run`, pero `check` se consulta mientras dura: si devuelve un error, el
/// programa se detiene. Solo para los que se pueden cortar sin dejar nada a
/// medias en el sistema.
pub fn run_while(program: &str, args: &[&OsStr], check: impl Fn() -> Result<()>) -> Result<i32> {
    let io = |e| Error::io("ejecutar una herramienta de Windows", e);
    let mut child = system_program(program)?
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(io)?;
    loop {
        if let Some(status) = child.try_wait().map_err(io)? {
            let code = status.code().unwrap_or(-1);
            if code != 0 {
                tracing::error!(program, code, ?args, "terminó con error");
            }
            return Ok(code);
        }
        if let Err(e) = check() {
            tracing::warn!(program, "se detiene: {e}");
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn pnputil(args: &[&OsStr]) -> Result<()> {
    match run("pnputil.exe", args)? {
        0 => Ok(()),
        code => Err(Error::Pnputil(code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_programa_se_puede_detener() {
        let start = std::time::Instant::now();
        let args = ["-n".as_ref(), "30".as_ref(), "127.0.0.1".as_ref()];
        let stopped = run_while("ping.exe", &args, || Err(Error::TimedOut));
        assert!(matches!(stopped, Err(Error::TimedOut)));
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(run_while("hostname.exe", &[], || Ok(())).unwrap(), 0);
    }

    #[test]
    fn los_programas_se_buscan_solo_en_system32() {
        let command = system_program("pnputil.exe").unwrap();
        let path = PathBuf::from(command.get_program());
        assert!(path.is_absolute() && path.is_file(), "{}", path.display());
    }
}
