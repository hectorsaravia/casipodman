use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::podman::cli::{build_command, spawn_error, CliBackend};
use crate::podman::command::{
    image_build_command, image_history_command, image_prune_command, image_rm_command, image_inspect_command, inspect_command, kube_generate_command, logs_command,
    run_command, search_command, stats_command, BuildOptions, ContainerAction, RunOptions,
};
use crate::podman::containerfile;
use crate::podman::models::{ContainerSummary, ImageSummary, SearchResult, StatsSample, SystemInfo, VolumeSummary};
use crate::podman::{PodmanBackend, PodmanError};

pub struct AppState {
    pub backend: Arc<CliBackend>,
    pub log_tasks: Mutex<HashMap<String, JoinHandle<()>>>,
    pub stats_tasks: Mutex<HashMap<String, JoinHandle<()>>>,
    pub build_task: Mutex<Option<BuildTask>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            backend: Arc::new(CliBackend::new()),
            log_tasks: Mutex::new(HashMap::new()),
            stats_tasks: Mutex::new(HashMap::new()),
            build_task: Mutex::new(None),
        }
    }
}

#[tauri::command]
pub async fn system_info(state: State<'_, AppState>) -> Result<SystemInfo, PodmanError> {
    state.backend.system_info().await
}

#[tauri::command]
pub async fn list_containers(state: State<'_, AppState>, all: bool) -> Result<Vec<ContainerSummary>, PodmanError> {
    state.backend.list_containers(all).await
}

#[tauri::command]
pub async fn container_action(state: State<'_, AppState>, id: String, action: ContainerAction) -> Result<(), PodmanError> {
    state.backend.container_action(&id, action).await
}

#[tauri::command]
pub async fn list_images(state: State<'_, AppState>) -> Result<Vec<ImageSummary>, PodmanError> {
    state.backend.list_images().await
}

/// Elimina una imagen (`podman image rm`); con `force` también sus contenedores.
#[tauri::command]
pub async fn remove_image(state: State<'_, AppState>, id: String, force: bool) -> Result<(), PodmanError> {
    state.backend.remove_image(&id, force).await
}

/// `podman image prune`; devuelve los IDs eliminados.
#[tauri::command]
pub async fn prune_images(state: State<'_, AppState>, all: bool) -> Result<Vec<String>, PodmanError> {
    state.backend.prune_images(all).await
}

/// Crea y arranca un contenedor (`podman run --detach`); devuelve su ID.
#[tauri::command]
pub async fn run_container(state: State<'_, AppState>, options: RunOptions) -> Result<String, PodmanError> {
    state.backend.run_container(&options).await
}

#[tauri::command]
pub async fn list_volumes(state: State<'_, AppState>) -> Result<Vec<VolumeSummary>, PodmanError> {
    state.backend.list_volumes().await
}

#[tauri::command]
pub async fn search_images(state: State<'_, AppState>, term: String) -> Result<Vec<SearchResult>, PodmanError> {
    state.backend.search(&term).await
}

#[tauri::command]
pub async fn inspect_container(state: State<'_, AppState>, id: String) -> Result<Box<RawValue>, PodmanError> {
    state.backend.inspect_container(&id).await
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreviewKind {
    Container { action: ContainerAction },
    Logs { follow: bool },
    Inspect,
    Stats,
    Kube,
    ImageInspect,
    ImageHistory,
    ImageRm { force: bool },
    ImagePrune { all: bool },
    Run { options: RunOptions },
    Build {
        /// Containerfile guardado en disco; sin él se muestra `Containerfile`.
        file: Option<String>,
        context: Option<String>,
        #[serde(default)]
        options: BuildOptions,
    },
    StartMachine,
    Search,
}

/// Devuelve el comando CLI equivalente (para copiar). Misma construcción que la ejecución real.
#[tauri::command]
pub fn preview_command(kind: PreviewKind, target: Option<String>) -> String {
    let t = target.unwrap_or_default();
    match kind {
        PreviewKind::Container { action } => action.command(&t).to_display_string(),
        PreviewKind::Logs { follow } => logs_command(&t, follow, 500).to_display_string(),
        PreviewKind::Inspect => inspect_command(&t).to_display_string(),
        PreviewKind::Stats => stats_command(&t, STATS_INTERVAL_SECS).to_display_string(),
        PreviewKind::Kube => kube_generate_command(&t).to_display_string(),
        PreviewKind::ImageInspect => image_inspect_command(&t).to_display_string(),
        PreviewKind::ImageHistory => image_history_command(&t).to_display_string(),
        PreviewKind::ImageRm { force } => image_rm_command(&t, force).to_display_string(),
        PreviewKind::ImagePrune { all } => image_prune_command(all).to_display_string(),
        PreviewKind::Run { options } => run_command(&options).to_display_string(),
        PreviewKind::Build { file, context, options } => {
            let file = non_empty(file).unwrap_or_else(|| "Containerfile".into());
            let context = non_empty(context).unwrap_or_else(|| ".".into());
            image_build_command(&file, &context, &options, None).to_display_string()
        }
        PreviewKind::StartMachine => "podman machine start".to_string(),
        PreviewKind::Search => search_command(&t).to_display_string(),
    }
}

#[tauri::command]
pub async fn start_logs(app: AppHandle, state: State<'_, AppState>, id: String, follow: bool) -> Result<(), PodmanError> {
    stop_logs_inner(&state, &id).await;
    let cmd = logs_command(&id, follow, 500);
    let mut child = build_command(state.backend.binary(), &cmd)
        .spawn()
        .map_err(spawn_error)?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let event = format!("logs://{id}");

    let handle = tokio::spawn(async move {
        let mut tasks = Vec::new();
        if let Some(s) = stdout {
            tasks.push(pump(app.clone(), event.clone(), s));
        }
        if let Some(s) = stderr {
            tasks.push(pump(app.clone(), event.clone(), s));
        }
        for t in tasks {
            let _ = t.await;
        }
        let _ = child.wait().await;
        let _ = app.emit(&format!("{event}/end"), ());
    });
    // Dos `start_logs` a la vez para el mismo id pasan los dos el `stop` de arriba:
    // la tarea que se reemplaza aquí se aborta, o quedaría viva sin control.
    if let Some(old) = state.log_tasks.lock().await.insert(id, handle) {
        old.abort();
    }
    Ok(())
}

fn pump<R: tokio::io::AsyncRead + Unpin + Send + 'static>(app: AppHandle, event: String, r: R) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut lines = BufReader::new(r).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let _ = app.emit(&event, line);
        }
    })
}

async fn stop_logs_inner(state: &AppState, id: &str) {
    if let Some(h) = state.log_tasks.lock().await.remove(id) {
        h.abort(); // al abortar se suelta `child` y kill_on_drop lo termina
    }
}

#[tauri::command]
pub async fn stop_logs(state: State<'_, AppState>, id: String) -> Result<(), PodmanError> {
    stop_logs_inner(&state, &id).await;
    Ok(())
}

/// Intervalo de muestreo de `podman stats`, en segundos.
const STATS_INTERVAL_SECS: u32 = 2;

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StatsEvent {
    Sample(StatsSample),
    Error { message: String },
    End,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Lanza `podman stats` en continuo y envía cada muestra por `on_event`.
/// Termina con `stop_stats`, cuando el proceso acaba o cuando el canal se cierra.
#[tauri::command]
pub async fn start_stats(state: State<'_, AppState>, id: String, on_event: Channel<StatsEvent>) -> Result<(), PodmanError> {
    stop_stats_inner(&state, &id).await;
    let cmd = stats_command(&id, STATS_INTERVAL_SECS);
    let mut child = build_command(state.backend.binary(), &cmd)
        .spawn()
        .map_err(spawn_error)?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take().map(|s| {
        tokio::spawn(async move {
            let mut buf = String::new();
            let _ = BufReader::new(s).read_to_string(&mut buf).await;
            buf
        })
    });

    let handle = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Some(mut sample) = StatsSample::parse_line(&line) else { continue };
                sample.ts = now_ms();
                if on_event.send(StatsEvent::Sample(sample)).is_err() {
                    break; // la vista ya no escucha
                }
            }
        }
        let _ = child.kill().await;
        if let Some(task) = stderr {
            let err = task.await.unwrap_or_default();
            let err = err.trim();
            if !err.is_empty() {
                let _ = on_event.send(StatsEvent::Error { message: err.to_string() });
            }
        }
        let _ = on_event.send(StatsEvent::End);
    });
    // Igual que en `start_logs`: no dejar viva una tarea reemplazada.
    if let Some(old) = state.stats_tasks.lock().await.insert(id, handle) {
        old.abort();
    }
    Ok(())
}

async fn stop_stats_inner(state: &AppState, id: &str) {
    if let Some(h) = state.stats_tasks.lock().await.remove(id) {
        h.abort(); // igual que en los logs: kill_on_drop termina el proceso
    }
}

#[tauri::command]
pub async fn stop_stats(state: State<'_, AppState>, id: String) -> Result<(), PodmanError> {
    stop_stats_inner(&state, &id).await;
    Ok(())
}

#[tauri::command]
pub async fn kube_generate(state: State<'_, AppState>, id: String) -> Result<String, PodmanError> {
    state.backend.kube_generate(&id).await
}

#[tauri::command]
pub async fn inspect_image(state: State<'_, AppState>, id: String) -> Result<Box<RawValue>, PodmanError> {
    state.backend.inspect_image(&id).await
}

/// Containerfile aproximado, reconstruido desde el historial de capas.
#[tauri::command]
pub async fn image_containerfile(state: State<'_, AppState>, id: String) -> Result<String, PodmanError> {
    let history = state.backend.image_history(&id).await?;
    Ok(containerfile::reconstruct(&id, &history))
}

/// Tamaño máximo de un archivo de texto que se abre en el visor o se guarda.
const MAX_TEXT_FILE: u64 = 2 * 1024 * 1024;

/// Lee un archivo de texto elegido por el usuario (YAML, Containerfile…).
#[tauri::command]
pub async fn read_text_file(path: String) -> Result<String, String> {
    let meta = tokio::fs::metadata(&path).await.map_err(|e| format!("No se pudo abrir {path}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{path} no es un archivo"));
    }
    if meta.len() > MAX_TEXT_FILE {
        return Err(format!("El archivo es demasiado grande ({} KB, máximo {} KB)", meta.len() / 1024, MAX_TEXT_FILE / 1024));
    }
    let bytes = tokio::fs::read(&path).await.map_err(|e| format!("No se pudo leer {path}: {e}"))?;
    String::from_utf8(bytes).map_err(|_| "El archivo no es texto UTF-8".to_string())
}

/// Guarda un archivo de texto en la ruta elegida por el usuario (el Containerfile de Construir).
/// Sobrescribe el archivo si existe; la carpeta tiene que existir.
#[tauri::command]
pub async fn write_text_file(path: String, contents: String) -> Result<(), String> {
    if contents.len() as u64 > MAX_TEXT_FILE {
        return Err(format!("El texto es demasiado grande ({} KB, máximo {} KB)", contents.len() / 1024, MAX_TEXT_FILE / 1024));
    }
    if tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_dir()) {
        return Err(format!("{path} es una carpeta"));
    }
    tokio::fs::write(&path, contents).await.map_err(|e| format!("No se pudo guardar {path}: {e}"))
}

/// Una construcción en curso: su tarea y la carpeta temporal con el Containerfile.
pub struct BuildTask {
    handle: JoinHandle<()>,
    dir: PathBuf,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BuildEvent {
    Line { text: String },
    Done { success: bool, image_id: Option<String>, error: Option<String> },
}

#[derive(Deserialize)]
pub struct BuildRequest {
    containerfile: String,
    /// Carpeta de contexto; sin ella se usa una vacía (solo con el Containerfile).
    context: Option<String>,
    /// Etiqueta, `--build-arg` y `--no-cache`.
    #[serde(default)]
    options: BuildOptions,
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Envía cada línea como evento; devuelve la última que empiece por "Error:".
fn pump_build<R: tokio::io::AsyncRead + Unpin + Send + 'static>(
    on_event: Channel<BuildEvent>,
    r: R,
) -> JoinHandle<Option<String>> {
    tokio::spawn(async move {
        let mut last_error = None;
        let mut lines = BufReader::new(r).lines();
        while let Ok(Some(text)) = lines.next_line().await {
            if text.starts_with("Error:") {
                last_error = Some(text.trim_start_matches("Error:").trim().to_string());
            }
            let _ = on_event.send(BuildEvent::Line { text });
        }
        last_error
    })
}

/// Escribe el Containerfile en una carpeta temporal y lanza `podman build`.
/// La salida llega línea a línea por `on_event` y termina con `Done`.
#[tauri::command]
pub async fn start_build(
    state: State<'_, AppState>,
    request: BuildRequest,
    on_event: Channel<BuildEvent>,
) -> Result<(), PodmanError> {
    let mut slot = state.build_task.lock().await;
    if slot.as_ref().is_some_and(|b| !b.handle.is_finished()) {
        return Err(PodmanError::CommandFailed("ya hay una construcción en curso".into()));
    }
    request.options.validate().map_err(PodmanError::CommandFailed)?;

    let io = |e: std::io::Error| PodmanError::CommandFailed(e.to_string());
    let dir = std::env::temp_dir().join(format!("casipodman-build-{}-{}", std::process::id(), now_ms()));
    tokio::fs::create_dir_all(&dir).await.map_err(io)?;
    let file = dir.join("Containerfile");
    let iid = dir.join("iid");
    tokio::fs::write(&file, &request.containerfile).await.map_err(io)?;

    let context = match non_empty(request.context) {
        Some(c) => {
            let is_dir = tokio::fs::metadata(&c).await.map(|m| m.is_dir()).unwrap_or(false);
            if !is_dir {
                let _ = tokio::fs::remove_dir_all(&dir).await;
                return Err(PodmanError::CommandFailed(format!("la carpeta de contexto no existe: {c}")));
            }
            c
        }
        None => dir.to_string_lossy().into_owned(),
    };
    let cmd = image_build_command(&file.to_string_lossy(), &context, &request.options, Some(&iid.to_string_lossy()));
    // La salida empieza con el comando exacto que se ejecuta (rutas temporales incluidas),
    // para que el log guardado diga cómo se obtuvo.
    let _ = on_event.send(BuildEvent::Line { text: format!("$ {}", cmd.to_display_string()) });
    let mut child = match build_command(state.backend.binary(), &cmd).spawn() {
        Ok(child) => child,
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(spawn_error(e));
        }
    };
    let stdout = child.stdout.take().map(|s| pump_build(on_event.clone(), s));
    let stderr = child.stderr.take().map(|s| pump_build(on_event.clone(), s));

    let task_dir = dir.clone();
    let handle = tokio::spawn(async move {
        let mut error = None;
        for t in [stdout, stderr].into_iter().flatten() {
            if let Ok(Some(e)) = t.await {
                error = Some(e);
            }
        }
        let status = child.wait().await;
        let success = status.as_ref().map(|s| s.success()).unwrap_or(false);
        let image_id = match success {
            true => tokio::fs::read_to_string(&iid).await.ok().map(|s| s.trim().to_string()),
            false => None,
        };
        if !success && error.is_none() {
            error = Some(match status {
                Ok(s) => format!("podman build terminó con {s}"),
                Err(e) => e.to_string(),
            });
        }
        let _ = tokio::fs::remove_dir_all(&task_dir).await;
        let _ = on_event.send(BuildEvent::Done { success, image_id, error });
    });
    *slot = Some(BuildTask { handle, dir });
    Ok(())
}

/// Cancela la construcción en curso (mata el proceso de podman).
#[tauri::command]
pub async fn cancel_build(state: State<'_, AppState>) -> Result<(), PodmanError> {
    if let Some(b) = state.build_task.lock().await.take() {
        b.handle.abort(); // kill_on_drop termina podman
        let _ = tokio::fs::remove_dir_all(&b.dir).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("casipodman-test-{name}-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn write_and_read_text_file() {
        let dir = temp_dir("write");
        let path = dir.join("Containerfile").to_string_lossy().into_owned();
        write_text_file(path.clone(), "FROM alpine\n".into()).await.unwrap();
        assert_eq!(read_text_file(path.clone()).await.unwrap(), "FROM alpine\n");
        // Sobrescribe el contenido anterior por completo.
        write_text_file(path.clone(), "FROM scratch".into()).await.unwrap();
        assert_eq!(read_text_file(path).await.unwrap(), "FROM scratch");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn write_text_file_errors() {
        let dir = temp_dir("write-errors");
        let as_str = |p: PathBuf| p.to_string_lossy().into_owned();
        assert!(write_text_file(as_str(dir.clone()), "x".into()).await.unwrap_err().contains("es una carpeta"));
        assert!(write_text_file(as_str(dir.join("no-existe").join("C")), "x".into()).await.is_err());
        let big = "x".repeat(MAX_TEXT_FILE as usize + 1);
        assert!(write_text_file(as_str(dir.join("C")), big).await.unwrap_err().contains("demasiado grande"));
        assert!(!dir.join("C").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
