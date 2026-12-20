use std::path::PathBuf;
use std::process::Stdio;

use serde_json::value::RawValue;
use tokio::process::Command;

use super::command::{
    image_history_command, image_inspect_command, image_prune_command, image_rm_command, images_command, inspect_command,
    kube_generate_command, parse_pruned_ids, parse_run_id, ps_command, run_command, search_command, volume_ls_command, ContainerAction,
    PodmanCommand, RunOptions,
};
use super::containerfile::HistoryEntry;
use super::models::{ContainerSummary, ImageSummary, SearchResult, SystemInfo, VolumeSummary};
use super::PodmanError;

pub struct CliBackend {
    binary: PathBuf,
}

/// Localiza el binario de podman.
fn find_binary() -> PathBuf {
    #[cfg(windows)]
    {
        let default = PathBuf::from(r"C:\Program Files\RedHat\Podman\podman.exe");
        if default.exists() {
            return default;
        }
    }
    PathBuf::from("podman")
}

/// Crea un `Command` sin shell y, en Windows, sin ventana de consola.
pub fn build_command(binary: &PathBuf, cmd: &PodmanCommand) -> Command {
    let mut c = Command::new(binary);
    c.args(&cmd.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(target_os = "linux")]
    clean_appimage_env(&mut c);
    c
}

/// Error al lanzar el proceso de podman: si no existe el ejecutable, `NotFound`
/// (no "inicia la máquina", que confunde a quien no tiene podman instalado).
pub fn spawn_error(e: std::io::Error) -> PodmanError {
    if e.kind() == std::io::ErrorKind::NotFound {
        PodmanError::NotFound
    } else {
        PodmanError::Unavailable(e.to_string())
    }
}

/// Variables a las que el AppRun de un AppImage antepone rutas dentro de `$APPDIR`.
/// Sin limpiarlas, `podman` (y conmon, crun, netavark…) cargarían las librerías
/// empaquetadas en el AppImage en lugar de las del sistema.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const APPIMAGE_VARS: &[&str] = &[
    "LD_LIBRARY_PATH",
    "XDG_DATA_DIRS",
    "PYTHONPATH",
    "PERLLIB",
    "QT_PLUGIN_PATH",
    "GI_TYPELIB_PATH",
    "GSETTINGS_SCHEMA_DIR",
    "GIO_MODULE_DIR",
    "GTK_PATH",
    "GTK_EXE_PREFIX",
    "GTK_DATA_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GDK_PIXBUF_MODULE_FILE",
];

/// Si la app corre como AppImage, deja a los procesos hijos el entorno original
/// del usuario: quita de cada variable las entradas que apuntan a `$APPDIR`.
#[cfg(target_os = "linux")]
fn clean_appimage_env(c: &mut Command) {
    let (Some(_), Ok(appdir)) = (std::env::var_os("APPIMAGE"), std::env::var("APPDIR")) else {
        return;
    };
    for var in APPIMAGE_VARS {
        let Ok(value) = std::env::var(var) else { continue };
        match strip_appdir(&value, &appdir) {
            Some(kept) => c.env(var, kept),
            None => c.env_remove(var),
        };
    }
}

/// Quita de una lista separada por `:` las rutas dentro de `appdir`.
/// Devuelve `None` si no queda ninguna.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn strip_appdir(value: &str, appdir: &str) -> Option<String> {
    let appdir = appdir.trim_end_matches('/');
    if appdir.is_empty() {
        return Some(value.to_string());
    }
    let kept: Vec<&str> = value
        .split(':')
        .filter(|p| !p.is_empty() && *p != appdir && !p.starts_with(&format!("{appdir}/")))
        .collect();
    (!kept.is_empty()).then(|| kept.join(":"))
}

impl CliBackend {
    pub fn new() -> Self {
        Self { binary: find_binary() }
    }

    pub fn binary(&self) -> &PathBuf {
        &self.binary
    }

    async fn run(&self, cmd: &PodmanCommand) -> Result<String, PodmanError> {
        let out = build_command(&self.binary, cmd).output().await.map_err(spawn_error)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(PodmanError::CommandFailed(err))
        }
    }

    async fn run_json<T: serde::de::DeserializeOwned>(&self, cmd: &PodmanCommand) -> Result<T, PodmanError> {
        let out = self.run(cmd).await?;
        let trimmed = out.trim();
        let text = if trimmed.is_empty() { "[]" } else { trimmed };
        serde_json::from_str(text).map_err(|e| PodmanError::Parse(e.to_string()))
    }
}

impl Default for CliBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Operaciones de la app: cada una ejecuta un `podman …` construido en `command.rs`.
impl CliBackend {
    /// Versión de podman; además comprueba que el servicio (o la `podman machine`) responde.
    pub async fn system_info(&self) -> Result<SystemInfo, PodmanError> {
        let out = self
            .run(&PodmanCommand::new(["version", "--format", "{{.Client.Version}}"]))
            .await?;
        self.run(&PodmanCommand::new(["info", "--format", "{{.Version.Version}}"]))
            .await
            .map_err(|e| match e {
                PodmanError::CommandFailed(m) => PodmanError::Unavailable(m),
                other => other,
            })?;
        Ok(SystemInfo { version: out.trim().to_string() })
    }

    pub async fn list_containers(&self, all: bool) -> Result<Vec<ContainerSummary>, PodmanError> {
        self.run_json(&ps_command(all)).await
    }

    pub async fn container_action(&self, id: &str, action: ContainerAction) -> Result<(), PodmanError> {
        self.run(&action.command(id)).await.map(|_| ())
    }

    pub async fn list_images(&self) -> Result<Vec<ImageSummary>, PodmanError> {
        self.run_json(&images_command()).await
    }

    pub async fn list_volumes(&self) -> Result<Vec<VolumeSummary>, PodmanError> {
        self.run_json(&volume_ls_command()).await
    }

    pub async fn search(&self, term: &str) -> Result<Vec<SearchResult>, PodmanError> {
        self.run_json(&search_command(term)).await
    }

    /// JSON de `inspect` sin reinterpretar, para conservar el orden de las claves.
    pub async fn inspect_container(&self, id: &str) -> Result<Box<RawValue>, PodmanError> {
        let items: Vec<Box<RawValue>> = self.run_json(&inspect_command(id)).await?;
        items
            .into_iter()
            .next()
            .ok_or_else(|| PodmanError::CommandFailed(format!("no existe el contenedor {id}")))
    }

    pub async fn kube_generate(&self, id: &str) -> Result<String, PodmanError> {
        self.run(&kube_generate_command(id)).await
    }

    /// JSON de `podman image inspect` sin reinterpretar.
    pub async fn inspect_image(&self, id: &str) -> Result<Box<RawValue>, PodmanError> {
        let items: Vec<Box<RawValue>> = self.run_json(&image_inspect_command(id)).await?;
        items
            .into_iter()
            .next()
            .ok_or_else(|| PodmanError::CommandFailed(format!("no existe la imagen {id}")))
    }

    pub async fn image_history(&self, id: &str) -> Result<Vec<HistoryEntry>, PodmanError> {
        self.run_json(&image_history_command(id)).await
    }

    pub async fn remove_image(&self, id: &str, force: bool) -> Result<(), PodmanError> {
        self.run(&image_rm_command(id, force)).await.map(|_| ())
    }

    /// Devuelve los IDs de las imágenes eliminadas.
    pub async fn prune_images(&self, all: bool) -> Result<Vec<String>, PodmanError> {
        Ok(parse_pruned_ids(&self.run(&image_prune_command(all)).await?))
    }

    /// Crea y arranca un contenedor (`podman run --detach`); devuelve su ID.
    pub async fn run_container(&self, opts: &RunOptions) -> Result<String, PodmanError> {
        opts.validate().map_err(PodmanError::CommandFailed)?;
        let out = self.run(&run_command(opts)).await?;
        parse_run_id(&out).ok_or_else(|| PodmanError::Parse("podman run no devolvió el ID del contenedor".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::{spawn_error, strip_appdir};
    use crate::podman::PodmanError;
    use std::io::{Error, ErrorKind};

    #[test]
    fn spawn_error_distinguishes_missing_binary() {
        assert!(matches!(spawn_error(Error::from(ErrorKind::NotFound)), PodmanError::NotFound));
        assert!(matches!(spawn_error(Error::from(ErrorKind::PermissionDenied)), PodmanError::Unavailable(_)));
    }

    const APPDIR: &str = "/tmp/.mount_CasipoAbc";

    #[test]
    fn strip_keeps_user_paths() {
        let v = "/tmp/.mount_CasipoAbc/usr/lib/:/tmp/.mount_CasipoAbc/lib/:/opt/mine/lib";
        assert_eq!(strip_appdir(v, APPDIR).as_deref(), Some("/opt/mine/lib"));
    }

    #[test]
    fn strip_removes_everything_from_appdir() {
        let v = "/tmp/.mount_CasipoAbc//usr/lib/gtk-3.0";
        assert_eq!(strip_appdir(v, APPDIR), None);
        assert_eq!(strip_appdir("/tmp/.mount_CasipoAbc/usr/lib/::", APPDIR), None);
    }

    #[test]
    fn strip_xdg_data_dirs() {
        let v = "/tmp/.mount_CasipoAbc/usr/share:/usr/share:/tmp/.mount_CasipoAbc/usr/share/:/usr/local/share";
        assert_eq!(strip_appdir(v, APPDIR).as_deref(), Some("/usr/share:/usr/local/share"));
    }

    #[test]
    fn strip_does_not_match_sibling_prefix() {
        assert_eq!(strip_appdir("/tmp/.mount_CasipoAbcd/lib", APPDIR).as_deref(), Some("/tmp/.mount_CasipoAbcd/lib"));
    }
}
