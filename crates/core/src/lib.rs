//! Lógica de DriverPilot. No depende de Tauri: se prueba sin interfaz y sin
//! permisos de administrador.

pub mod devices;
pub mod error;
pub mod model;

pub use error::{Error, Result};
