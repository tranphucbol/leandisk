pub mod access;
// The one module with `unsafe`: two libc calls for APFS sizes (decision 008).
#[expect(unsafe_code)]
pub mod apfs;
pub mod commands;
pub mod error;
pub mod scan;
pub mod tree;
pub mod update;
pub mod volumes;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(commands::AppState::default())
        .manage(update::AppUpdates::default())
        .setup(|app| Ok(update::setup(app.handle())?))
        .invoke_handler(tauri::generate_handler![
            commands::list_volumes,
            commands::quick_places,
            commands::start_scan,
            commands::cancel_scan,
            commands::node_view,
            commands::node_info,
            commands::largest_files,
            commands::search,
            commands::reveal,
            commands::open_path,
            commands::open_full_disk_access_settings,
            commands::full_disk_access,
            commands::delete_items,
            update::update_status,
            update::check_for_updates,
            update::download_update,
            update::restart_to_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
