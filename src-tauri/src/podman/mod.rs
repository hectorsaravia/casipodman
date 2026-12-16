pub mod cli;
pub mod command;
pub mod models;

use async_trait::async_trait;
use serde::Serialize;
use serde_json::value::RawValue;

use command::ContainerAction;
use models::{ContainerSummary, ImageSummary, SearchResult, SystemInfo, VolumeSummary};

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

/// Abstracción sobre cómo se habla con Podman (CLI hoy, API REST mañana).
#[async_trait]
pub trait PodmanBackend: Send + Sync {
    async fn system_info(&self) -> Result<SystemInfo, PodmanError>;
    async fn list_containers(&self, all: bool) -> Result<Vec<ContainerSummary>, PodmanError>;
    async fn container_action(&self, id: &str, action: ContainerAction) -> Result<(), PodmanError>;
    async fn list_images(&self) -> Result<Vec<ImageSummary>, PodmanError>;
    async fn list_volumes(&self) -> Result<Vec<VolumeSummary>, PodmanError>;
    async fn search(&self, term: &str) -> Result<Vec<SearchResult>, PodmanError>;
    /// JSON de `inspect` sin reinterpretar, para conservar el orden de las claves.
    async fn inspect_container(&self, id: &str) -> Result<Box<RawValue>, PodmanError>;
}
