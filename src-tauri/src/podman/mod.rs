pub mod cli;
pub mod command;
pub mod containerfile;
pub mod models;

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum PodmanError {
    #[error("No se encontró el ejecutable de podman. ¿Está instalado y en el PATH?")]
    NotFound,
    #[error("Podman no responde. Si usas Windows, inicia la máquina: podman machine start. Detalle: {0}")]
    Unavailable(String),
    #[error("El comando falló: {0}")]
    CommandFailed(String),
    #[error("Respuesta de podman no válida: {0}")]
    Parse(String),
}

impl Serialize for PodmanError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
