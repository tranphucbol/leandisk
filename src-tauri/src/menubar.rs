//! The menu bar item: the startup disk's free space and a menu to open, scan and quit (decision
//! 014). It reads the figure from the mounted volumes and never scans.

use std::fs;
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::error::{Error, Result};
use crate::settings::{self, MENU_SETTINGS};
use crate::update;
use crate::volumes::{self, Volume};

pub const MAIN_WINDOW: &str = "main";
/// Sent to the window when a menu item needs it: open, scan a path, or choose a folder.
pub const ACTION_EVENT: &str = "menubar-action";
/// Sent with the new [`Display`] whenever the preference changes, from the menu or the window.
pub const CHANGED_EVENT: &str = "menubar-changed";
const TRAY_ID: &str = "leandisk-menubar";
const REFRESH_EVERY: Duration = Duration::from_secs(60);
const PREFERENCES_FILE: &str = "menubar.json";
const WARN_FREE_RATIO: f64 = 0.10;
const CRITICAL_FREE_RATIO: f64 = 0.05;
const CRITICAL_FREE_BYTES: u64 = 5_000_000_000;
const HYSTERESIS_RATIO: f64 = 0.02;
const STARTUP_MOUNT: &str = "/";
const ICON: &[u8] = include_bytes!("../icons/menubar@2x.png");
const ICON_LOW: &[u8] = include_bytes!("../icons/menubar-low@2x.png");
/// tray-icon draws an image at one point per pixel and shrinks anything taller than 22pt to 22pt
/// (`MAX_ICON_HEIGHT` in tray-icon 0.27). The 36px glyph padded to 44px lands at 22pt with two
/// pixels per point, so the 18pt glyph stays sharp on Retina instead of being stretched.
const ICON_PIXELS: u32 = 44;
const RGBA: usize = 4;
/// Decimal units, as Finder counts.
const DECIMAL: f64 = 1000.0;
/// Below ten of a unit the figure keeps one decimal: "9.5G", "1.2T".
const TENTHS_BELOW: f64 = 10.0;
/// Short form for the menu bar title, long form for the tooltip and the menu.
const UNITS: [(&str, &str); 7] = [
    ("B", "bytes"),
    ("K", "KB"),
    ("M", "MB"),
    ("G", "GB"),
    ("T", "TB"),
    ("P", "PB"),
    ("E", "EB"),
];
const MENU_OPEN: &str = "menubar-open";
const MENU_SCAN: &str = "menubar-scan";
const MENU_CHOOSE: &str = "menubar-choose-folder";
const MENU_CHECK_UPDATES: &str = "menubar-check-for-updates";
const MENU_QUIT: &str = "menubar-quit";
const MENU_VOLUME_PREFIX: &str = "menubar-volume-";
const DISPLAYS: [(&str, &str, Display); 3] = [
    ("menubar-free-space", "Free Space", Display::FreeSpace),
    ("menubar-icon-only", "Icon Only", Display::IconOnly),
    ("menubar-hidden", "Hidden", Display::Hidden),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Display {
    #[default]
    FreeSpace,
    IconOnly,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    #[default]
    Normal,
    Warning,
    Critical,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MenubarAction {
    action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    display: Display,
}

/// Free space by default; an unreadable file counts as the default.
pub fn load(dir: &Path) -> Display {
    fs::read(dir.join(PREFERENCES_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Preferences>(&bytes).ok())
        .map_or_else(Display::default, |preferences| preferences.display)
}

pub fn save(dir: &Path, display: Display) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec(&Preferences { display }).map_err(io::Error::other)?;
    fs::write(dir.join(PREFERENCES_FILE), json)
}

/// The number and the unit's index into `UNITS`.
fn scaled(bytes: u64) -> (String, usize) {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value.round() >= DECIMAL && unit + 1 < UNITS.len() {
        value /= DECIMAL;
        unit += 1;
    }
    let number = if unit > 0 && (value * 10.0).round() < TENTHS_BELOW * 10.0 {
        format!("{value:.1}")
    } else {
        (value.round() as u64).to_string()
    };
    (number, unit)
}

/// The menu bar title: "78G", "1.2T", "512M".
pub fn figure(free: u64) -> String {
    let (number, unit) = scaled(free);
    format!("{number}{}", UNITS[unit].0)
}

fn human(bytes: u64) -> String {
    let (number, unit) = scaled(bytes);
    format!("{number} {}", UNITS[unit].1)
}

/// A level is entered at its threshold and left only once free space is `HYSTERESIS_RATIO` of the
/// disk above it, so a figure hovering at the line does not flip the glyph every minute.
pub fn level(prev: Level, free: u64, total: u64) -> Level {
    if total == 0 {
        return Level::Normal;
    }
    let (free, total) = (free as f64, total as f64);
    let margin = |at: Level| if prev >= at { HYSTERESIS_RATIO } else { 0.0 };
    let critical = margin(Level::Critical);
    let warning = margin(Level::Warning);
    if free < (CRITICAL_FREE_RATIO + critical) * total
        || free < CRITICAL_FREE_BYTES as f64 + critical * total
    {
        Level::Critical
    } else if free < (WARN_FREE_RATIO + warning) * total {
        Level::Warning
    } else {
        Level::Normal
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Startup {
    name: String,
    mount_point: String,
    free: u64,
    total: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct Look {
    title: Option<String>,
    low: bool,
    tooltip: Option<String>,
    visible: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct MenuModel {
    headers: Vec<String>,
    startup: Option<String>,
    display: Display,
}

#[derive(Default)]
struct Inner {
    display: Display,
    level: Level,
    startup: Option<Startup>,
    headers: Vec<String>,
    /// What the tray shows now; `None` until first applied.
    look: Option<Look>,
    menu: Option<MenuModel>,
}

impl Inner {
    fn read(&mut self, volumes: &[Volume]) {
        self.headers = volumes
            .iter()
            .map(|v| format!("{}  {} free", v.name, human(v.available)))
            .collect();
        self.startup = volumes
            .iter()
            .find(|v| v.mount_point == STARTUP_MOUNT)
            .map(|v| Startup {
                name: v.name.clone(),
                mount_point: v.mount_point.clone(),
                free: v.available,
                total: v.total,
            });
        if let Some(startup) = &self.startup {
            self.level = level(self.level, startup.free, startup.total);
        }
    }

    fn wanted_look(&self) -> Look {
        Look {
            title: self
                .startup
                .as_ref()
                .filter(|_| self.display == Display::FreeSpace)
                .map(|s| figure(s.free)),
            low: self.level != Level::Normal,
            tooltip: self
                .startup
                .as_ref()
                .map(|s| format!("{} - {} free of {}", s.name, human(s.free), human(s.total))),
            visible: self.display != Display::Hidden,
        }
    }

    fn wanted_menu(&self) -> MenuModel {
        MenuModel {
            headers: self.headers.clone(),
            startup: self.startup.as_ref().map(|s| s.name.clone()),
            display: self.display,
        }
    }
}

/// The tray's last state, so a refresh only touches what changed.
#[derive(Default)]
pub struct Menubar {
    inner: Mutex<Inner>,
}

fn icon(low: bool) -> tauri::Result<Image<'static>> {
    let glyph = Image::from_bytes(if low { ICON_LOW } else { ICON })?;
    let (width, height) = (glyph.width() as usize, glyph.height() as usize);
    let side = ICON_PIXELS as usize;
    let (left, top) = (
        side.saturating_sub(width) / 2,
        side.saturating_sub(height) / 2,
    );
    let mut rgba = vec![0; side * side * RGBA];
    for (y, row) in glyph
        .rgba()
        .chunks_exact(width * RGBA)
        .enumerate()
        .take(side)
    {
        let at = ((top + y) * side + left) * RGBA;
        let len = row.len().min((side - left) * RGBA);
        rgba[at..at + len].copy_from_slice(&row[..len]);
    }
    Ok(Image::new_owned(rgba, ICON_PIXELS, ICON_PIXELS))
}

/// Adds the item, hidden when the saved preference says so, and refreshes it now and every
/// `REFRESH_EVERY` on its own thread.
pub fn setup<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let display = load(&app.path().app_config_dir()?);
    app.state::<Menubar>().inner.lock().display = display;
    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon(false)?)
        .show_menu_on_left_click(true)
        .on_menu_event(on_menu)
        .build(app)?;
    if display == Display::Hidden {
        tray.set_visible(false)?;
    }

    let timer = app.clone();
    thread::Builder::new()
        .name("menubar-refresh".into())
        .spawn(move || {
            loop {
                refresh(&timer);
                thread::sleep(REFRESH_EVERY);
            }
        })?;
    Ok(())
}

/// Reads the volumes again and updates the item. Touches the disk, so never call it on the main
/// thread.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    let volumes = match volumes::list_volumes() {
        Ok(volumes) => volumes,
        Err(error) => {
            eprintln!("menu bar: could not list volumes: {error}");
            return;
        }
    };
    app.state::<Menubar>().inner.lock().read(&volumes);
    if let Err(error) = apply(app) {
        eprintln!("menu bar: could not update the item: {error}");
    }
}

fn apply<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    let (was, look, menu) = {
        let state = app.state::<Menubar>();
        let mut inner = state.inner.lock();
        let look = inner.wanted_look();
        let was = inner.look.replace(look.clone());
        let menu = inner.wanted_menu();
        let menu = (inner.menu.as_ref() != Some(&menu)).then(|| {
            inner.menu = Some(menu.clone());
            menu
        });
        (was, look, menu)
    };
    if was.as_ref().map(|w| &w.title) != Some(&look.title) {
        tray.set_title(look.title.as_deref())?;
    }
    if was.as_ref().map(|w| w.low) != Some(look.low) {
        tray.set_icon_templated(Some(icon(look.low)?))?;
    }
    if was.as_ref().map(|w| &w.tooltip) != Some(&look.tooltip) {
        tray.set_tooltip(look.tooltip.as_deref())?;
    }
    if let Some(menu) = menu {
        tray.set_menu(Some(build_menu(app, &menu)?))?;
    }
    if was.as_ref().map(|w| w.visible) != Some(look.visible) {
        tray.set_visible(look.visible)?;
    }
    Ok(())
}

fn build_menu<R: Runtime>(app: &AppHandle<R>, model: &MenuModel) -> tauri::Result<Menu<R>> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::new(app)?;
    for (index, header) in model.headers.iter().enumerate() {
        let id = format!("{MENU_VOLUME_PREFIX}{index}");
        menu.append(&MenuItem::with_id(app, id, header, false, None::<&str>)?)?;
    }
    if !model.headers.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&item(MENU_OPEN, "Open leandisk")?)?;
    if let Some(name) = &model.startup {
        menu.append(&item(MENU_SCAN, &format!("Scan {name}"))?)?;
    }
    menu.append(&item(MENU_CHOOSE, "Choose folder…")?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let shown = Submenu::new(app, "Show in Menu Bar", true)?;
    for (id, text, display) in DISPLAYS {
        let checked = model.display == display;
        shown.append(&CheckMenuItem::with_id(
            app,
            id,
            text,
            true,
            checked,
            None::<&str>,
        )?)?;
    }
    menu.append(&shown)?;
    menu.append(&item(MENU_SETTINGS, "Settings…")?)?;
    menu.append(&item(MENU_CHECK_UPDATES, "Check for Updates…")?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item(MENU_QUIT, "Quit leandisk")?)?;
    Ok(menu)
}

/// The tray's handler sees every menu event of the app, so it acts only on its own ids.
fn on_menu<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id = event.id().as_ref();
    match id {
        MENU_OPEN => ask_window(app, "open", None),
        MENU_SCAN => {
            let path = app
                .state::<Menubar>()
                .inner
                .lock()
                .startup
                .as_ref()
                .map(|s| s.mount_point.clone());
            ask_window(app, "scan", path);
        }
        MENU_CHOOSE => ask_window(app, "chooseFolder", None),
        MENU_SETTINGS => settings::open(app),
        MENU_CHECK_UPDATES => {
            show_main(app);
            update::check_from_menu(app);
        }
        MENU_QUIT => app.exit(0),
        _ => {
            if let Some(&(_, _, display)) = DISPLAYS.iter().find(|(item, _, _)| *item == id) {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = set_display(&app, display) {
                        eprintln!("menu bar: {error}");
                    }
                });
            }
        }
    }
}

fn ask_window<R: Runtime>(app: &AppHandle<R>, action: &str, path: Option<String>) {
    show_main(app);
    let payload = MenubarAction {
        action: action.to_owned(),
        path,
    };
    if let Err(error) = app.emit_to(MAIN_WINDOW, ACTION_EVENT, payload) {
        eprintln!("menu bar: could not ask the window to {action}: {error}");
    }
}

/// Brings the window back after it was closed to the menu bar or minimized.
pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    let shown = window
        .show()
        .and_then(|()| window.unminimize())
        .and_then(|()| window.set_focus());
    if let Err(error) = shown {
        eprintln!("could not show the window: {error}");
    }
}

pub fn display<R: Runtime>(app: &AppHandle<R>) -> Display {
    app.state::<Menubar>().inner.lock().display
}

/// Saves the preference, applies it and tells the window. Writes a file, so never on the main
/// thread.
pub fn set_display<R: Runtime>(app: &AppHandle<R>, display: Display) -> Result<()> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|error| Error::Msg(format!("could not find the settings folder: {error}")))?;
    save(&dir, display).map_err(|error| {
        Error::Msg(format!(
            "could not save {}: {error}",
            dir.join(PREFERENCES_FILE).display()
        ))
    })?;
    {
        let state = app.state::<Menubar>();
        let mut inner = state.inner.lock();
        inner.display = display;
        // A click on the checked item unchecks it in AppKit; rebuilding puts the tick back.
        inner.menu = None;
    }
    apply(app)
        .map_err(|error| Error::Msg(format!("could not update the menu bar item: {error}")))?;
    if let Err(error) = app.emit(CHANGED_EVENT, display) {
        eprintln!("menu bar: could not tell the window: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn given_78_gb_free_when_formatted_then_78g() {
        assert_eq!(figure(78 * GB + 300_000_000), "78G");
        assert_eq!(figure(512_000_000), "512M");
        assert_eq!(figure(9_500_000_000), "9.5G");
        assert_eq!(figure(999_700_000_000), "1.0T");
    }

    #[test]
    fn given_1_2_tb_free_when_formatted_then_1_2t() {
        assert_eq!(figure(1_200 * GB), "1.2T");
        assert_eq!(human(494 * GB), "494 GB");
    }

    #[test]
    fn given_free_just_above_warning_when_falling_then_warning() {
        let total = 1_000 * GB;
        let before = level(Level::Normal, 101 * GB, total);
        assert_eq!(before, Level::Normal);
        assert_eq!(level(before, 99 * GB, total), Level::Warning);
    }

    #[test]
    fn given_warning_when_free_rises_within_hysteresis_then_stays_warning() {
        let total = 1_000 * GB;
        assert_eq!(level(Level::Warning, 110 * GB, total), Level::Warning);
        assert_eq!(level(Level::Warning, 125 * GB, total), Level::Normal);
    }

    #[test]
    fn given_under_5_gb_free_on_large_disk_when_levelled_then_critical() {
        assert_eq!(level(Level::Normal, 4 * GB, 2_000 * GB), Level::Critical);
        assert_eq!(
            level(Level::Normal, 4_500_000_000, 64 * GB),
            Level::Critical
        );
    }

    #[test]
    fn given_no_preferences_file_when_loaded_then_free_space() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load(tmp.path()), Display::FreeSpace);
    }

    #[test]
    fn given_saved_icon_only_when_loaded_then_icon_only() {
        let tmp = tempfile::tempdir().unwrap();
        save(tmp.path(), Display::IconOnly).unwrap();
        assert_eq!(load(tmp.path()), Display::IconOnly);
        assert_eq!(
            fs::read_to_string(tmp.path().join(PREFERENCES_FILE)).unwrap(),
            r#"{"display":"iconOnly"}"#
        );
    }
}
