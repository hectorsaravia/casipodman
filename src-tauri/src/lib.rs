mod commands;
mod podman;

use std::time::Duration;

use tauri::Manager;

/// La ventana principal arranca oculta y la muestra el frontend al montarse (evita el destello
/// blanco con el tema oscuro). Si el frontend no llega a hacerlo, se muestra pasado este tiempo.
const SHOW_WINDOW_FALLBACK: Duration = Duration::from_secs(3);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::AppState::new())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                std::thread::spawn(move || {
                    std::thread::sleep(SHOW_WINDOW_FALLBACK);
                    if !window.is_visible().unwrap_or(true) {
                        let _ = window.show();
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system_info,
            commands::list_containers,
            commands::container_action,
            commands::list_images,
            commands::remove_image,
            commands::prune_images,
            commands::run_container,
            commands::list_volumes,
            commands::search_images,
            commands::inspect_container,
            commands::preview_command,
            commands::start_logs,
            commands::stop_logs,
            commands::start_stats,
            commands::stop_stats,
            commands::kube_generate,
            commands::inspect_image,
            commands::image_containerfile,
            commands::read_text_file,
            commands::write_text_file,
            commands::start_build,
            commands::cancel_build,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
