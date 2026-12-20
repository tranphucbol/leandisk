//! What the Settings panel changes that lives in Rust: whether closing the window keeps the app in
//! the menu bar, opening at login, and automatic update checks. The menu bar display stays in
//! `menubar` and the theme in the window (decision 014).

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::menu::{MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_autostart::ManagerExt;

use crate::error::{Error, Result};
use crate::menubar::{self, Display};
use crate::update::{self, AppUpdates};

/// Sent to the window by Settings… in the app menu and the menu bar item's menu.
pub const OPEN_EVENT: &str = "open-settings";
pub const MENU_SETTINGS: &str = "settings";
const ACCELERATOR: &str = "CmdOrCtrl+,";
const PREFERENCES_FILE: &str = "window.json";
/// After About and the two update items `update::setup` puts there.
const APP_MENU_POSITION: usize = 3;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    keep_running: bool,
}

pub struct Settings {
    keep_running: AtomicBool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keep_running: AtomicBool::new(true),
        }
    }
}

/// Everything the panel shows, read in one call when it opens.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    menubar: Display,
    keep_running: bool,
    open_at_login: bool,
    check_automatically: bool,
    version: String,
}

/// On by default; an unreadable file counts as the default.
pub fn load(dir: &Path) -> bool {
    fs::read(dir.join(PREFERENCES_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Preferences>(&bytes).ok())
        .is_none_or(|preferences| preferences.keep_running)
}

pub fn save(dir: &Path, keep_running: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec(&Preferences { keep_running }).map_err(io::Error::other)?;
    fs::write(dir.join(PREFERENCES_FILE), json)
}

fn config_dir<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf> {
    app.path()
        .app_config_dir()
        .map_err(|error| Error::Msg(format!("could not find the settings folder: {error}")))
}

/// Reads the saved switch and adds Settings… (⌘,) to the app menu. Runs after `update::setup`,
/// which builds that menu.
pub fn setup<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let keep = load(&app.path().app_config_dir()?);
    app.state::<Settings>()
        .keep_running
        .store(keep, Ordering::Relaxed);

    let item = MenuItem::with_id(app, MENU_SETTINGS, "Settings…", true, Some(ACCELERATOR))?;
    let separator = PredefinedMenuItem::separator(app)?;
    if let Some(menu) = app.menu()
        && let Some(app_menu) = menu.items()?.first().and_then(|item| item.as_submenu())
    {
        app_menu.insert_items(&[&separator, &item], APP_MENU_POSITION)?;
    }
    app.on_menu_event(|app, event: MenuEvent| {
        if event.id().as_ref() == MENU_SETTINGS {
            open(app);
        }
    });
    Ok(())
}

pub fn open<R: Runtime>(app: &AppHandle<R>) {
    menubar::show_main(app);
    if let Err(error) = app.emit_to(menubar::MAIN_WINDOW, OPEN_EVENT, ()) {
        eprintln!("could not open Settings: {error}");
    }
}

pub fn keep_running<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<Settings>().keep_running.load(Ordering::Relaxed)
}

/// Asks launchd whether the login item exists, so never on the main thread.
pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Result<Snapshot> {
    let open_at_login = app
        .autolaunch()
        .is_enabled()
        .map_err(|error| Error::Msg(format!("could not read the login item: {error}")))?;
    Ok(Snapshot {
        menubar: menubar::display(app),
        keep_running: keep_running(app),
        open_at_login,
        check_automatically: app.state::<AppUpdates>().automatic(),
        version: app.package_info().version.to_string(),
    })
}

pub fn set_keep_running<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<()> {
    let dir = config_dir(app)?;
    save(&dir, on).map_err(|error| {
        Error::Msg(format!(
            "could not save {}: {error}",
            dir.join(PREFERENCES_FILE).display()
        ))
    })?;
    app.state::<Settings>()
        .keep_running
        .store(on, Ordering::Relaxed);
    Ok(())
}

/// Adds or removes the LaunchAgent in ~/Library/LaunchAgents that opens leandisk at login.
pub fn set_open_at_login<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<()> {
    let launch = app.autolaunch();
    let done = if on {
        launch.enable()
    } else {
        launch.disable()
    };
    done.map_err(|error| Error::Msg(format!("could not change the login item: {error}")))
}

pub fn set_check_automatically<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<()> {
    update::set_automatic(app, on)
}

#[tauri::command]
pub async fn settings(app: AppHandle) -> Result<Snapshot> {
    tauri::async_runtime::spawn_blocking(move || snapshot(&app))
        .await
        .map_err(|error| Error::Msg(error.to_string()))?
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Switch {
    KeepRunning,
    OpenAtLogin,
    CheckAutomatically,
}

#[tauri::command]
pub async fn set_setting(app: AppHandle, switch: Switch, on: bool) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || match switch {
        Switch::KeepRunning => set_keep_running(&app, on),
        Switch::OpenAtLogin => set_open_at_login(&app, on),
        Switch::CheckAutomatically => set_check_automatically(&app, on),
    })
    .await
    .map_err(|error| Error::Msg(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_no_preferences_file_when_loaded_then_keeps_running() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(load(tmp.path()));
    }

    #[test]
    fn given_saved_off_when_loaded_then_closing_quits() {
        let tmp = tempfile::tempdir().unwrap();
        save(tmp.path(), false).unwrap();
        assert!(!load(tmp.path()));
        assert_eq!(
            fs::read_to_string(tmp.path().join(PREFERENCES_FILE)).unwrap(),
            r#"{"keepRunning":false}"#
        );
    }
}
