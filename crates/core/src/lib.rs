//! Lógica de DriverPilot. No depende de Tauri: se prueba sin interfaz y sin
//! permisos de administrador.

mod date;
pub mod devices;
pub mod error;
pub mod matching;
pub mod model;
pub mod sources;
pub mod wu_service;

pub use error::{Error, Result};
