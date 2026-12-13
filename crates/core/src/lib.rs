//! Lógica de DriverPilot. No depende de Tauri: se prueba sin interfaz y sin
//! permisos de administrador.

pub mod com;
mod date;
pub mod devices;
pub mod error;
pub mod installer;
pub mod matching;
pub mod model;
pub mod safety;
pub mod sources;
pub mod wu_service;

pub use error::{Error, Result};
