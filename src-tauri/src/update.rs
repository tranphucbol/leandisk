//! Self-update from GitHub releases through tauri-plugin-updater (decision 010).
//!
//! The state machine is generic over a [`Source`] and a [`Sink`] so the tests drive it without a
//! network or a window; the app plugs in [`GitHub`] and its `AppHandle`.

use std::fs;
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Url};
use tauri_plugin_updater::UpdaterExt;

use crate::commands::PROGRESS_EVERY;
use crate::error::{Error, Result};

pub const UPDATE_STATE_EVENT: &str = "update-state";
/// Sent when the window owes the user a dialog: a check they asked for has finished, or a download
/// or install they started has failed.
pub const UPDATE_ANSWER_EVENT: &str = "update-answer";
/// Points the check at another `latest.json` for a live test. The public key stays the one built
/// in, so the override can only offer what the owner signed.
const ENDPOINT_ENV: &str = "LEANDISK_UPDATE_ENDPOINT";
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// Lets the window draw first; a check on the very first frame competes with the volume list.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
/// The owner's choice (plan 001, row 10). The thread sleeps on the monotonic clock, which stops
/// while the Mac sleeps, so a check can come later than two wall-clock hours.
const CHECK_INTERVAL: Duration = Duration::from_secs(2 * 60 * 60);
const TRANSLOCATION_MARKER: &str = "/AppTranslocation/";
const DISK_IMAGE_PREFIX: &str = "/Volumes/";
const BUNDLE_EXTENSION: &str = "app";
/// `leandisk.app/Contents/MacOS/leandisk`: the executable sits three levels below the bundle.
const EXECUTABLE_DEPTH: usize = 3;
const WRITE_PROBE_PREFIX: &str = ".leandisk-write-probe-";
const PREFERENCES_FILE: &str = "updates.json";
const RELEASE_PAGE: &str = "https://github.com/tranphucbol/leandisk/releases/tag/v";
const MENU_CHECK: &str = "check-for-updates";
const MENU_AUTOMATIC: &str = "check-automatically";
const NOTHING_TO_DOWNLOAD: &str = "No update is waiting to be downloaded.";
const NOTHING_TO_INSTALL: &str = "No update is ready to install.";

/// Why this copy of leandisk cannot replace itself. Checked before any request is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ineligibility {
    /// Not inside a `.app` bundle: `tauri dev` or a bare binary.
    Unpackaged,
    /// Gatekeeper runs a quarantined app from a random read-only copy.
    Translocated,
    /// Opened straight from the mounted DMG.
    DiskImage,
    /// The folder holding the app is not writable; the plugin would ask for an admin password.
    NotWritable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "phase",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateStatus {
    Idle,
    Checking,
    Current {
        version: String,
    },
    Unsupported {
        reason: Ineligibility,
    },
    Available {
        version: String,
        release_page: String,
    },
    Downloading {
        version: String,
        received: u64,
        total: Option<u64>,
    },
    Ready {
        version: String,
        release_page: String,
    },
    Failed {
        message: String,
        detail: String,
    },
}

/// A failed step, split by what the user can do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The updater refused to start for this copy, e.g. its path runs through a symlink.
    Unusable(String),
    Unreachable(String),
    /// The download started but did not finish; the offer stands, so pressing Update retries.
    Interrupted(String),
    Unverified(String),
    Install(String),
}

impl Failure {
    fn message(&self) -> &'static str {
        match self {
            Failure::Unusable(_) => {
                "This copy of leandisk can't update itself. Install the next version from the DMG."
            }
            Failure::Unreachable(_) => "Couldn't reach GitHub to check for updates.",
            Failure::Interrupted(_) => {
                "The download stopped before it finished. Press Update to try again."
            }
            Failure::Unverified(_) => "This update couldn't be verified, so it wasn't installed.",
            Failure::Install(_) => {
                "The update couldn't be installed. This version is still in place."
            }
        }
    }

    fn detail(&self) -> &str {
        match self {
            Failure::Unusable(detail)
            | Failure::Unreachable(detail)
            | Failure::Interrupted(detail)
            | Failure::Unverified(detail)
            | Failure::Install(detail) => detail,
        }
    }

    fn status(&self) -> UpdateStatus {
        UpdateStatus::Failed {
            message: self.message().to_string(),
            detail: self.detail().to_string(),
        }
    }
}

pub struct Found<U> {
    pub version: String,
    pub update: U,
}

/// Where checks, downloads and installs go.
pub trait Source: Sync {
    type Update: Send + Sync + 'static;
    fn current_version(&self) -> String;
    fn check(
        &self,
    ) -> impl Future<Output = std::result::Result<Option<Found<Self::Update>>, Failure>> + Send;
    fn download(
        &self,
        update: &Self::Update,
        on_chunk: impl FnMut(u64, Option<u64>) + Send,
    ) -> impl Future<Output = std::result::Result<Vec<u8>, Failure>> + Send;
    fn install(&self, update: &Self::Update, payload: &[u8]) -> std::result::Result<(), Failure>;
}

/// Where status changes go.
pub trait Sink: Sync {
    fn changed(&self, status: &UpdateStatus);
    fn answer(&self, status: &UpdateStatus);
}

impl<R: Runtime> Sink for AppHandle<R> {
    fn changed(&self, status: &UpdateStatus) {
        let _ = self.emit(UPDATE_STATE_EVENT, status);
    }

    fn answer(&self, status: &UpdateStatus) {
        let _ = self.emit(UPDATE_ANSWER_EVENT, status);
    }
}

struct Inner<U> {
    status: UpdateStatus,
    found: Option<Arc<U>>,
    payload: Option<Vec<u8>>,
    /// A manual check arrived while an automatic one was running; its result is answered.
    owe_answer: bool,
}

pub struct Updates<U> {
    inner: Mutex<Inner<U>>,
    automatic: AtomicBool,
}

impl<U> Default for Updates<U> {
    fn default() -> Self {
        Updates {
            inner: Mutex::new(Inner {
                status: UpdateStatus::Idle,
                found: None,
                payload: None,
                owe_answer: false,
            }),
            automatic: AtomicBool::new(true),
        }
    }
}

impl<U: Send + Sync + 'static> Updates<U> {
    pub fn status(&self) -> UpdateStatus {
        self.inner.lock().status.clone()
    }

    pub fn automatic(&self) -> bool {
        self.automatic.load(Ordering::Relaxed)
    }

    pub fn set_automatic(&self, on: bool) {
        self.automatic.store(on, Ordering::Relaxed);
    }

    fn publish(&self, sink: &impl Sink, status: UpdateStatus) -> UpdateStatus {
        self.inner.lock().status = status.clone();
        sink.changed(&status);
        status
    }

    /// One check. `manual` means the user asked: the result is answered in a dialog. An update
    /// already found, downloading or ready is not checked again; a manual check answers with it.
    pub async fn check<S: Source<Update = U>>(
        &self,
        source: &S,
        ineligible: Option<Ineligibility>,
        manual: bool,
        sink: &impl Sink,
    ) -> UpdateStatus {
        {
            let mut inner = self.inner.lock();
            match &inner.status {
                UpdateStatus::Checking => {
                    inner.owe_answer |= manual;
                    return inner.status.clone();
                }
                UpdateStatus::Available { .. }
                | UpdateStatus::Downloading { .. }
                | UpdateStatus::Ready { .. } => {
                    let status = inner.status.clone();
                    drop(inner);
                    if manual {
                        sink.answer(&status);
                    }
                    return status;
                }
                _ => {}
            }
            inner.status = match ineligible {
                Some(reason) => UpdateStatus::Unsupported { reason },
                None => UpdateStatus::Checking,
            };
            inner.owe_answer = manual && ineligible.is_none();
        }
        let status = self.status();
        sink.changed(&status);
        if let UpdateStatus::Unsupported { .. } = status {
            if manual {
                sink.answer(&status);
            }
            return status;
        }

        let outcome = source.check().await;
        let (status, owe_answer) = {
            let mut inner = self.inner.lock();
            inner.status = match outcome {
                Ok(Some(found)) => {
                    inner.found = Some(Arc::new(found.update));
                    UpdateStatus::Available {
                        release_page: release_page(&found.version),
                        version: found.version,
                    }
                }
                Ok(None) => UpdateStatus::Current {
                    version: source.current_version(),
                },
                Err(failure) => failure.status(),
            };
            (inner.status.clone(), std::mem::take(&mut inner.owe_answer))
        };
        sink.changed(&status);
        if owe_answer {
            sink.answer(&status);
        }
        status
    }

    /// Downloads and verifies the update found by the last check. A failure leaves it available,
    /// so the chip offers it again.
    pub async fn download<S: Source<Update = U>>(
        &self,
        source: &S,
        sink: &impl Sink,
    ) -> Result<()> {
        let (update, version) = {
            let inner = self.inner.lock();
            match (&inner.status, &inner.found) {
                (UpdateStatus::Available { version, .. }, Some(update)) => {
                    (Arc::clone(update), version.clone())
                }
                _ => return Err(Error::Msg(NOTHING_TO_DOWNLOAD.to_string())),
            }
        };
        self.publish(
            sink,
            UpdateStatus::Downloading {
                version: version.clone(),
                received: 0,
                total: None,
            },
        );

        let mut received = 0;
        let mut shown = Instant::now();
        let outcome = source
            .download(&update, |chunk, total| {
                received += chunk;
                if shown.elapsed() >= PROGRESS_EVERY {
                    shown = Instant::now();
                    self.publish(
                        sink,
                        UpdateStatus::Downloading {
                            version: version.clone(),
                            received,
                            total,
                        },
                    );
                }
            })
            .await;

        match outcome {
            Ok(payload) => {
                self.inner.lock().payload = Some(payload);
                self.publish(
                    sink,
                    UpdateStatus::Ready {
                        release_page: release_page(&version),
                        version,
                    },
                );
            }
            Err(failure) => {
                self.publish(
                    sink,
                    UpdateStatus::Available {
                        release_page: release_page(&version),
                        version,
                    },
                );
                sink.answer(&failure.status());
            }
        }
        Ok(())
    }

    /// Hands out the downloaded update for installing, once.
    fn take_ready(&self) -> Result<(Arc<U>, Vec<u8>)> {
        let mut inner = self.inner.lock();
        let ready = matches!(inner.status, UpdateStatus::Ready { .. });
        match (ready, inner.found.clone(), inner.payload.take()) {
            (true, Some(update), Some(payload)) => Ok((update, payload)),
            (_, _, payload) => {
                inner.payload = payload;
                Err(Error::Msg(NOTHING_TO_INSTALL.to_string()))
            }
        }
    }

    /// Swaps the bundle for the downloaded one. On failure the plugin has put the old bundle back;
    /// the update is dropped and the next check finds it again.
    pub fn install<S: Source<Update = U>>(&self, source: &S, sink: &impl Sink) -> Result<()> {
        let (update, payload) = self.take_ready()?;
        if let Err(failure) = source.install(&update, &payload) {
            self.inner.lock().found = None;
            let status = self.publish(sink, failure.status());
            sink.answer(&status);
            return Err(Error::Msg(format!(
                "{} {}",
                failure.message(),
                failure.detail()
            )));
        }
        Ok(())
    }

    /// What the two-hourly timer does: nothing at all when automatic checks are off.
    pub async fn tick<S: Source<Update = U>>(
        &self,
        source: &S,
        ineligible: Option<Ineligibility>,
        sink: &impl Sink,
    ) -> Option<UpdateStatus> {
        if !self.automatic() {
            return None;
        }
        Some(self.check(source, ineligible, false, sink).await)
    }
}

fn release_page(version: &str) -> String {
    format!("{RELEASE_PAGE}{version}")
}

/// What decides whether this copy may replace itself, gathered from the running executable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub bundle: Option<PathBuf>,
    pub folder_writable: bool,
}

impl Facts {
    pub fn gather() -> Facts {
        let bundle = std::env::current_exe().ok().and_then(|exe| bundle_of(&exe));
        let folder_writable = bundle
            .as_deref()
            .and_then(Path::parent)
            .is_some_and(writable);
        Facts {
            bundle,
            folder_writable,
        }
    }
}

/// Translocation is named before writability: a translocated copy is also read-only, and moving
/// it is the fix.
pub fn eligibility(facts: &Facts) -> Option<Ineligibility> {
    let Some(bundle) = &facts.bundle else {
        return Some(Ineligibility::Unpackaged);
    };
    if bundle.to_string_lossy().contains(TRANSLOCATION_MARKER) {
        Some(Ineligibility::Translocated)
    } else if facts.folder_writable {
        None
    } else if bundle.starts_with(DISK_IMAGE_PREFIX) {
        Some(Ineligibility::DiskImage)
    } else {
        Some(Ineligibility::NotWritable)
    }
}

fn bundle_of(executable: &Path) -> Option<PathBuf> {
    let bundle = executable.ancestors().nth(EXECUTABLE_DEPTH)?;
    let is_bundle = bundle
        .extension()
        .is_some_and(|ext| ext == BUNDLE_EXTENSION);
    is_bundle.then(|| bundle.to_path_buf())
}

/// Creating a file is the only reliable test: permissions, ACLs, SIP and read-only mounts all
/// answer through it.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!("{WRITE_PROBE_PREFIX}{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preferences {
    automatic: bool,
}

/// Automatic checks are on unless the user turned them off; an unreadable file counts as on.
fn load_automatic(dir: &Path) -> bool {
    fs::read(dir.join(PREFERENCES_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Preferences>(&bytes).ok())
        .is_none_or(|preferences| preferences.automatic)
}

fn save_automatic(dir: &Path, automatic: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec(&Preferences { automatic }).map_err(io::Error::other)?;
    fs::write(dir.join(PREFERENCES_FILE), json)
}

/// The plugin against GitHub releases, or against `LEANDISK_UPDATE_ENDPOINT` when set.
pub struct GitHub<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> GitHub<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        GitHub { app }
    }

    fn updater(&self) -> std::result::Result<tauri_plugin_updater::Updater, Failure> {
        let unusable = |error: tauri_plugin_updater::Error| Failure::Unusable(error.to_string());
        let mut builder = self.app.updater_builder().timeout(CHECK_TIMEOUT);
        if let Ok(endpoint) = std::env::var(ENDPOINT_ENV) {
            let url = Url::parse(&endpoint).map_err(|error| {
                Failure::Unusable(format!("{ENDPOINT_ENV}={endpoint}: {error}"))
            })?;
            builder = builder.endpoints(vec![url]).map_err(unusable)?;
        }
        builder.build().map_err(unusable)
    }
}

fn download_failure(error: tauri_plugin_updater::Error) -> Failure {
    use tauri_plugin_updater::Error as E;
    match error {
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => Failure::Unverified(error.to_string()),
        other => Failure::Interrupted(other.to_string()),
    }
}

impl<R: Runtime> Source for GitHub<R> {
    type Update = tauri_plugin_updater::Update;

    fn current_version(&self) -> String {
        self.app.package_info().version.to_string()
    }

    async fn check(&self) -> std::result::Result<Option<Found<Self::Update>>, Failure> {
        let updater = self.updater()?;
        let found = updater
            .check()
            .await
            .map_err(|error| Failure::Unreachable(error.to_string()))?;
        Ok(found.map(|update| Found {
            version: update.version.clone(),
            update,
        }))
    }

    async fn download(
        &self,
        update: &Self::Update,
        mut on_chunk: impl FnMut(u64, Option<u64>) + Send,
    ) -> std::result::Result<Vec<u8>, Failure> {
        update
            .download(|chunk, total| on_chunk(chunk as u64, total), || {})
            .await
            .map_err(download_failure)
    }

    fn install(&self, update: &Self::Update, payload: &[u8]) -> std::result::Result<(), Failure> {
        update
            .install(payload)
            .map_err(|error| Failure::Install(error.to_string()))
    }
}

pub type AppUpdates = Updates<tauri_plugin_updater::Update>;

async fn check_now<R: Runtime>(app: &AppHandle<R>, manual: bool) -> UpdateStatus {
    let updates = app.state::<AppUpdates>();
    let ineligible = eligibility(&Facts::gather());
    let status = updates
        .check(&GitHub::new(app.clone()), ineligible, manual, app)
        .await;
    eprintln!("update check (manual: {manual}): {status:?}");
    status
}

/// Reads the saved switch, adds the two update items to the app menu after About, and starts the
/// timer: a first check shortly after launch, then one every `CHECK_INTERVAL`.
pub fn setup<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let preferences = app.path().app_config_dir()?;
    let automatic = load_automatic(&preferences);
    app.state::<AppUpdates>().set_automatic(automatic);

    let menu = Menu::default(app)?;
    let check = MenuItem::with_id(app, MENU_CHECK, "Check for Updates…", true, None::<&str>)?;
    let switch = CheckMenuItem::with_id(
        app,
        MENU_AUTOMATIC,
        "Check for Updates Automatically",
        true,
        automatic,
        None::<&str>,
    )?;
    if let Some(app_menu) = menu.items()?.first().and_then(|item| item.as_submenu()) {
        app_menu.insert_items(&[&check, &switch], 1)?;
    }
    app.set_menu(menu)?;
    app.on_menu_event(move |app, event| on_menu(app, &event, &switch, &preferences));

    let timer = app.clone();
    thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            thread::sleep(FIRST_CHECK_DELAY);
            loop {
                let updates = timer.state::<AppUpdates>();
                let ineligible = eligibility(&Facts::gather());
                let source = GitHub::new(timer.clone());
                if let Some(status) =
                    tauri::async_runtime::block_on(updates.tick(&source, ineligible, &timer))
                {
                    eprintln!("update check (automatic): {status:?}");
                }
                thread::sleep(CHECK_INTERVAL);
            }
        })?;
    Ok(())
}

/// Check for Updates… from a menu: a manual check, answered in the window.
pub fn check_from_menu<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { check_now(&app, true).await });
}

fn on_menu<R: Runtime>(
    app: &AppHandle<R>,
    event: &MenuEvent,
    switch: &CheckMenuItem<R>,
    preferences: &Path,
) {
    match event.id().as_ref() {
        MENU_CHECK => check_from_menu(app),
        MENU_AUTOMATIC => {
            let updates = app.state::<AppUpdates>();
            let on = !updates.automatic();
            updates.set_automatic(on);
            let _ = switch.set_checked(on);
            if let Err(error) = save_automatic(preferences, on) {
                eprintln!(
                    "could not save the update switch in {}: {error}",
                    preferences.display()
                );
            }
        }
        _ => {}
    }
}

/// The Settings panel's switch: the same as the menu's, which it keeps ticked to match.
pub fn set_automatic<R: Runtime>(app: &AppHandle<R>, on: bool) -> Result<()> {
    let preferences = app
        .path()
        .app_config_dir()
        .map_err(|error| Error::Msg(format!("could not find the settings folder: {error}")))?;
    save_automatic(&preferences, on).map_err(|error| {
        Error::Msg(format!(
            "could not save the update switch in {}: {error}",
            preferences.display()
        ))
    })?;
    app.state::<AppUpdates>().set_automatic(on);
    let switch = app
        .menu()
        .and_then(|menu| {
            menu.items()
                .ok()?
                .first()?
                .as_submenu()?
                .get(MENU_AUTOMATIC)
        })
        .and_then(|item| item.as_check_menuitem().cloned());
    if let Some(switch) = switch {
        let _ = switch.set_checked(on);
    }
    Ok(())
}

#[tauri::command]
pub fn update_status(updates: State<'_, AppUpdates>) -> UpdateStatus {
    updates.status()
}

/// The menu's Check for Updates…, for the window: answers with `update-answer` too.
#[tauri::command]
pub async fn check_for_updates<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus> {
    Ok(check_now(&app, true).await)
}

#[tauri::command]
pub async fn download_update<R: Runtime>(
    app: AppHandle<R>,
    updates: State<'_, AppUpdates>,
) -> Result<()> {
    updates.download(&GitHub::new(app.clone()), &app).await
}

/// Installs the downloaded update and relaunches into it. Only returns on failure.
#[tauri::command]
pub async fn restart_to_update<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let installer = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        installer
            .state::<AppUpdates>()
            .install(&GitHub::new(installer.clone()), &installer)
    })
    .await
    .map_err(|error| Error::Msg(error.to_string()))??;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct Recorder {
        states: Mutex<Vec<UpdateStatus>>,
        answers: Mutex<Vec<UpdateStatus>>,
    }

    impl Sink for Recorder {
        fn changed(&self, status: &UpdateStatus) {
            self.states.lock().push(status.clone());
        }
        fn answer(&self, status: &UpdateStatus) {
            self.answers.lock().push(status.clone());
        }
    }

    /// Answers every check with `offer` and every download with `payload`; counts the calls.
    struct Fake {
        offer: std::result::Result<Option<&'static str>, Failure>,
        payload: std::result::Result<Vec<u8>, Failure>,
        install: std::result::Result<(), Failure>,
        checks: AtomicUsize,
        installed: Mutex<Option<Vec<u8>>>,
    }

    impl Fake {
        fn offering(version: Option<&'static str>) -> Fake {
            Fake {
                offer: Ok(version),
                payload: Ok(vec![1, 2, 3]),
                install: Ok(()),
                checks: AtomicUsize::new(0),
                installed: Mutex::new(None),
            }
        }
    }

    impl Source for Fake {
        type Update = String;

        fn current_version(&self) -> String {
            "0.1.0".into()
        }

        async fn check(&self) -> std::result::Result<Option<Found<String>>, Failure> {
            self.checks.fetch_add(1, Ordering::Relaxed);
            self.offer.clone().map(|offer| {
                offer.map(|version| Found {
                    version: version.into(),
                    update: version.into(),
                })
            })
        }

        async fn download(
            &self,
            _update: &String,
            mut on_chunk: impl FnMut(u64, Option<u64>) + Send,
        ) -> std::result::Result<Vec<u8>, Failure> {
            on_chunk(3, Some(3));
            self.payload.clone()
        }

        fn install(&self, _update: &String, payload: &[u8]) -> std::result::Result<(), Failure> {
            *self.installed.lock() = Some(payload.to_vec());
            self.install.clone()
        }
    }

    fn run<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    fn available(version: &str) -> UpdateStatus {
        UpdateStatus::Available {
            version: version.into(),
            release_page: release_page(version),
        }
    }

    fn facts(bundle: &str, folder_writable: bool) -> Facts {
        Facts {
            bundle: Some(PathBuf::from(bundle)),
            folder_writable,
        }
    }

    #[test]
    fn given_each_install_fact_when_decided_then_its_reason_is_named() {
        let cases = [
            (
                Facts {
                    bundle: None,
                    folder_writable: true,
                },
                Some(Ineligibility::Unpackaged),
            ),
            (
                facts(
                    "/private/var/folders/x/T/AppTranslocation/1F2E/d/leandisk.app",
                    true,
                ),
                Some(Ineligibility::Translocated),
            ),
            (
                facts("/Volumes/leandisk 0.2.0/leandisk.app", false),
                Some(Ineligibility::DiskImage),
            ),
            (
                facts("/Applications/leandisk.app", false),
                Some(Ineligibility::NotWritable),
            ),
            (facts("/Applications/leandisk.app", true), None),
        ];
        for (facts, expected) in cases {
            assert_eq!(eligibility(&facts), expected, "{facts:?}");
        }
    }

    #[test]
    fn given_an_app_on_an_external_writable_disk_when_decided_then_it_may_update() {
        assert_eq!(
            eligibility(&facts("/Volumes/External/Apps/leandisk.app", true)),
            None
        );
    }

    #[test]
    fn given_a_translocated_path_that_is_also_unwritable_when_decided_then_translocation_is_named()
    {
        assert_eq!(
            eligibility(&facts(
                "/private/var/folders/x/T/AppTranslocation/1F2E/d/leandisk.app",
                false
            )),
            Some(Ineligibility::Translocated)
        );
    }

    #[test]
    fn given_an_executable_path_when_read_then_only_a_bundle_counts() {
        assert_eq!(
            bundle_of(Path::new(
                "/Applications/leandisk.app/Contents/MacOS/leandisk"
            )),
            Some(PathBuf::from("/Applications/leandisk.app"))
        );
        assert_eq!(
            bundle_of(Path::new("/repo/src-tauri/target/debug/leandisk")),
            None
        );
        assert_eq!(bundle_of(Path::new("/leandisk")), None);
    }

    #[test]
    fn given_a_folder_when_probed_then_writability_is_read_and_no_probe_is_left() {
        let dir = tempfile::tempdir().unwrap();
        assert!(writable(dir.path()));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        assert!(!writable(&dir.path().join("missing")));
    }

    #[test]
    fn given_each_update_status_when_serialized_then_the_window_reads_its_phase() {
        let cases = [
            (UpdateStatus::Idle, r#"{"phase":"idle"}"#),
            (UpdateStatus::Checking, r#"{"phase":"checking"}"#),
            (
                UpdateStatus::Current {
                    version: "0.1.0".into(),
                },
                r#"{"phase":"current","version":"0.1.0"}"#,
            ),
            (
                UpdateStatus::Unsupported {
                    reason: Ineligibility::DiskImage,
                },
                r#"{"phase":"unsupported","reason":"diskImage"}"#,
            ),
            (
                available("0.2.0"),
                r#"{"phase":"available","version":"0.2.0","releasePage":"https://github.com/tranphucbol/leandisk/releases/tag/v0.2.0"}"#,
            ),
            (
                UpdateStatus::Downloading {
                    version: "0.2.0".into(),
                    received: 10,
                    total: None,
                },
                r#"{"phase":"downloading","version":"0.2.0","received":10,"total":null}"#,
            ),
            (
                UpdateStatus::Ready {
                    version: "0.2.0".into(),
                    release_page: release_page("0.2.0"),
                },
                r#"{"phase":"ready","version":"0.2.0","releasePage":"https://github.com/tranphucbol/leandisk/releases/tag/v0.2.0"}"#,
            ),
            (
                Failure::Unverified("bad".into()).status(),
                r#"{"phase":"failed","message":"This update couldn't be verified, so it wasn't installed.","detail":"bad"}"#,
            ),
        ];
        for (status, json) in cases {
            assert_eq!(serde_json::to_string(&status).unwrap(), json);
        }
    }

    #[test]
    fn given_an_ineligible_install_when_checked_then_no_request_is_made() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        let status = run(updates.check(&source, Some(Ineligibility::DiskImage), true, &sink));
        let expected = UpdateStatus::Unsupported {
            reason: Ineligibility::DiskImage,
        };
        assert_eq!(status, expected);
        assert_eq!(source.checks.load(Ordering::Relaxed), 0);
        assert_eq!(*sink.answers.lock(), vec![expected]);
    }

    #[test]
    fn given_a_newer_release_when_checked_automatically_then_it_is_offered_without_a_dialog() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        let status = run(updates.check(&source, None, false, &sink));
        assert_eq!(status, available("0.2.0"));
        assert_eq!(
            *sink.states.lock(),
            vec![UpdateStatus::Checking, available("0.2.0")]
        );
        assert!(sink.answers.lock().is_empty());
        assert!(
            updates.inner.lock().payload.is_none(),
            "nothing downloads before a press"
        );
    }

    #[test]
    fn given_no_newer_release_when_checked_by_hand_then_the_current_version_is_answered() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(None),
            Recorder::default(),
        );
        run(updates.check(&source, None, true, &sink));
        assert_eq!(
            *sink.answers.lock(),
            vec![UpdateStatus::Current {
                version: "0.1.0".into()
            }]
        );
    }

    #[test]
    fn given_github_unreachable_when_checked_automatically_then_nothing_is_answered() {
        let (updates, sink) = (Updates::default(), Recorder::default());
        let source = Fake {
            offer: Err(Failure::Unreachable("offline".into())),
            ..Fake::offering(None)
        };
        let status = run(updates.check(&source, None, false, &sink));
        assert_eq!(status, Failure::Unreachable("offline".into()).status());
        assert!(sink.answers.lock().is_empty());
    }

    #[test]
    fn given_a_check_in_progress_when_checked_again_then_the_current_status_returns() {
        let (updates, source, sink) = (
            Updates::<String>::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        updates.inner.lock().status = UpdateStatus::Checking;
        let status = run(updates.check(&source, None, true, &sink));
        assert_eq!(status, UpdateStatus::Checking);
        assert_eq!(source.checks.load(Ordering::Relaxed), 0);
        assert!(
            updates.inner.lock().owe_answer,
            "the running check answers the user"
        );
    }

    #[test]
    fn given_an_offered_update_when_checked_by_hand_then_the_offer_is_answered_without_a_request() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        run(updates.check(&source, None, false, &sink));
        run(updates.check(&source, None, true, &sink));
        assert_eq!(source.checks.load(Ordering::Relaxed), 1);
        assert_eq!(*sink.answers.lock(), vec![available("0.2.0")]);
    }

    #[test]
    fn given_an_offered_update_when_downloaded_then_it_is_ready_and_installs_that_payload() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        run(updates.check(&source, None, false, &sink));
        run(updates.download(&source, &sink)).unwrap();
        assert!(matches!(updates.status(), UpdateStatus::Ready { .. }));
        updates.install(&source, &sink).unwrap();
        assert_eq!(*source.installed.lock(), Some(vec![1, 2, 3]));
    }

    #[test]
    fn given_a_payload_that_fails_verification_when_downloaded_then_it_stays_offered_and_the_user_is_told()
     {
        let (updates, sink) = (Updates::default(), Recorder::default());
        let source = Fake {
            payload: Err(Failure::Unverified("signature".into())),
            ..Fake::offering(Some("0.2.0"))
        };
        run(updates.check(&source, None, false, &sink));
        run(updates.download(&source, &sink)).unwrap();
        assert_eq!(updates.status(), available("0.2.0"));
        assert_eq!(
            *sink.answers.lock(),
            vec![Failure::Unverified("signature".into()).status()]
        );
        assert!(updates.install(&source, &sink).is_err());
    }

    #[test]
    fn given_each_download_error_when_mapped_then_a_cut_connection_is_told_apart_from_a_bad_signature()
     {
        use tauri_plugin_updater::Error as E;
        let cut = download_failure(E::Network("connection reset".into()));
        assert!(
            matches!(&cut, Failure::Interrupted(detail) if detail.contains("connection reset"))
        );
        assert!(cut.message().contains("try again"));
        assert!(matches!(
            download_failure(E::MissingSignedVersion),
            Failure::Unverified(_)
        ));
    }

    #[test]
    fn given_nothing_offered_when_download_is_asked_then_it_is_refused() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(None),
            Recorder::default(),
        );
        assert!(run(updates.download(&source, &sink)).is_err());
    }

    #[test]
    fn given_no_downloaded_update_when_restart_is_asked_then_it_is_refused() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        run(updates.check(&source, None, false, &sink));
        assert!(updates.install(&source, &sink).is_err());
        assert!(source.installed.lock().is_none());
        assert_eq!(updates.status(), available("0.2.0"));
    }

    #[test]
    fn given_an_install_that_fails_when_restarting_then_the_failure_is_answered_and_nothing_is_ready()
     {
        let (updates, sink) = (Updates::default(), Recorder::default());
        let source = Fake {
            install: Err(Failure::Install("denied".into())),
            ..Fake::offering(Some("0.2.0"))
        };
        run(updates.check(&source, None, false, &sink));
        run(updates.download(&source, &sink)).unwrap();
        assert!(updates.install(&source, &sink).is_err());
        let failed = Failure::Install("denied".into()).status();
        assert_eq!(updates.status(), failed);
        assert_eq!(*sink.answers.lock(), vec![failed]);
        assert!(updates.install(&source, &sink).is_err(), "installs once");
    }

    #[test]
    fn given_automatic_checks_off_when_the_timer_fires_then_no_request_is_made() {
        let (updates, source, sink) = (
            Updates::default(),
            Fake::offering(Some("0.2.0")),
            Recorder::default(),
        );
        updates.set_automatic(false);
        assert_eq!(run(updates.tick(&source, None, &sink)), None);
        assert_eq!(source.checks.load(Ordering::Relaxed), 0);
        updates.set_automatic(true);
        assert_eq!(
            run(updates.tick(&source, None, &sink)),
            Some(available("0.2.0"))
        );
    }

    #[test]
    fn given_no_saved_switch_when_loaded_then_automatic_checks_are_on_until_turned_off() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_automatic(dir.path()));
        save_automatic(&dir.path().join("config"), false).unwrap();
        assert!(!load_automatic(&dir.path().join("config")));
        fs::write(dir.path().join(PREFERENCES_FILE), "not json").unwrap();
        assert!(load_automatic(dir.path()));
    }
}
