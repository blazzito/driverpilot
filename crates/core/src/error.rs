use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("No se pudo leer la lista de dispositivos de Windows: {0}")]
    EnumerateDevices(#[source] windows::core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
