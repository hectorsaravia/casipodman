mod commands;
mod podman;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(commands::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::system_info,
            commands::list_containers,
            commands::container_action,
            commands::list_images,
            commands::list_volumes,
            commands::search_images,
            commands::inspect_container,
            commands::preview_command,
            commands::start_logs,
            commands::stop_logs,
            commands::start_stats,
            commands::stop_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
