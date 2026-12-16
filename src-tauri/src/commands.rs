use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::value::RawValue;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::podman::cli::{build_command, CliBackend};
use crate::podman::command::{inspect_command, logs_command, search_command, ContainerAction};
use crate::podman::models::{ContainerSummary, ImageSummary, SearchResult, SystemInfo, VolumeSummary};
use crate::podman::{PodmanBackend, PodmanError};

pub struct AppState {
    pub backend: Arc<CliBackend>,
    pub log_tasks: Mutex<HashMap<String, JoinHandle<()>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self { backend: Arc::new(CliBackend::new()), log_tasks: Mutex::new(HashMap::new()) }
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
        .map_err(|e| PodmanError::Unavailable(e.to_string()))?;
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
    state.log_tasks.lock().await.insert(id, handle);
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
