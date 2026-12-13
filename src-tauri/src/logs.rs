//! Logs diarios en `%LOCALAPPDATA%\DriverPilot\logs`. Nunca salen del equipo.

use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};

/// Si los logs no se pueden crear, la app sigue sin ellos.
pub fn init() -> Option<WorkerGuard> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let dir = PathBuf::from(base).join("DriverPilot").join("logs");
    let file = match RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("app")
        .filename_suffix("log")
        .max_log_files(14)
        .build(&dir)
    {
        Ok(file) => file,
        Err(e) => {
            eprintln!("Sin logs en {}: {e}", dir.display());
            return None;
        }
    };
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(writer)
        .init();
    Some(guard)
}
