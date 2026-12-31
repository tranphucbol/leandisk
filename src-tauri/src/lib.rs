pub mod access;
// libc calls for folder listings and APFS sizes (decisions 008, 021).
#[expect(unsafe_code)]
pub mod apfs;
// One call, to map the scan's file into memory (decision 022).
#[expect(unsafe_code)]
mod arena;
pub mod builds;
pub mod commands;
pub mod docker;
pub mod error;
pub mod menubar;
pub mod scan;
pub mod settings;
pub mod tree;
pub mod trees;
pub mod update;
pub mod volumes;

use tauri::{Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .manage(commands::AppState::default())
        .manage(update::AppUpdates::default())
        .manage(menubar::Menubar::default())
        .manage(settings::Settings::default())
        .setup(|app| {
            update::setup(app.handle())?;
            settings::setup(app.handle())?;
            // The window works without the menu bar item, so a failure here does not stop launch.
            if let Err(error) = menubar::setup(app.handle()) {
                eprintln!("could not add the menu bar item: {error}");
            }
            Ok(())
        })
        // Closing the window keeps the app in the menu bar unless Settings says otherwise; Quit and
        // ⌘Q end it (decision 014).
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == menubar::MAIN_WINDOW
                && settings::keep_running(window.app_handle())
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    eprintln!("could not hide the window: {error}");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_volumes,
            commands::quick_places,
            commands::start_scan,
            commands::cancel_scan,
            commands::show_scan,
            commands::node_view,
            commands::node_info,
            commands::largest_files,
            commands::search,
            commands::reveal,
            commands::open_path,
            commands::open_full_disk_access_settings,
            commands::full_disk_access,
            commands::build_files,
            commands::docker_usage,
            commands::docker_remove,
            commands::delete_items,
            commands::menubar_preference,
            commands::set_menubar_preference,
            settings::settings,
            settings::set_setting,
            update::update_status,
            update::check_for_updates,
            update::download_update,
            update::restart_to_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Reopen { .. } = event {
                menubar::show_main(app);
            }
        });
}
