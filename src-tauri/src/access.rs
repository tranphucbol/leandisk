//! Whether macOS lets this app read the folders behind Full Disk Access. macOS has no public call
//! that answers it, so the check opens files that only Full Disk Access unlocks (decision 007).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::error::{Error, Result};

/// `EPERM` from `<sys/errno.h>`. Privacy protection (TCC) refuses with it; plain Unix permissions
/// refuse with `EACCES`, which says nothing about Full Disk Access.
const EPERM: i32 = 1;
/// World-readable on disk, so only privacy protection can refuse it. Present on every macOS.
const SYSTEM_TCC_DB: &str = "/Library/Application Support/com.apple.TCC/TCC.db";
/// Folders under the home folder that privacy protection guards, tried when the first is missing.
const HOME_PROBES: [&str; 2] = ["Library/Safari", "Library/Mail"];

/// The Full Disk Access list in System Settings (macOS 13 and later). The pane id and anchor come
/// from macOS 27.0 itself: `CFBundleIdentifier` and `allowsXAppleSystemPreferencesURLScheme` in
/// `/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex/Contents/Info.plist`,
/// and `Privacy_AllFiles` in that extension's `PrivacySecurity.searchTerms`.
const FULL_DISK_ACCESS_PANE: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_AllFiles";
/// The same list in System Preferences on macOS 11 and 12, which knows only the old pane id (the
/// extension's `legacyBundleIdentifier`).
const LEGACY_FULL_DISK_ACCESS_PANE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
/// Privacy & Security without the anchor: the least a later macOS should still open.
const PRIVACY_SECURITY_PANE: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension";
const SYSTEM_SETTINGS: &str = "com.apple.systempreferences";
/// What the window shows when no attempt opened System Settings.
pub const SETTINGS_UNOPENED: &str = "Couldn't open System Settings. Open it yourself and go to \
                                     Privacy & Security, then Full Disk Access.";

/// Arguments to `open`, tried in order until one succeeds. A System Settings that has been open for
/// days can stop answering: `open` then fails after two seconds with error -1712 (Apple event timed
/// out) for every URL, so the last two attempts start a fresh instance with `-n`, which does take it.
const SETTINGS_ATTEMPTS: [&[&str]; 4] = [
    &[FULL_DISK_ACCESS_PANE],
    &[LEGACY_FULL_DISK_ACCESS_PANE],
    &["-n", "-b", SYSTEM_SETTINGS, FULL_DISK_ACCESS_PANE],
    &["-n", "-b", SYSTEM_SETTINGS, PRIVACY_SECURITY_PANE],
];
/// How `open` reports error -1712. After it, another URL to the same stuck instance would only wait
/// two more seconds, so only the attempts that start a fresh one are left.
const APPLE_EVENT_TIMED_OUT: &str = "-1712";
const NEW_INSTANCE: &str = "-n";

/// Opens System Settings at the Full Disk Access list. Blocks for up to a few seconds per failed
/// attempt, so call it off the main thread.
pub fn open_settings() -> Result<()> {
    open_first(&SETTINGS_ATTEMPTS, run_open)
}

fn run_open(args: &[&str]) -> std::result::Result<(), String> {
    let output = Command::new("open")
        .args(args)
        .output()
        .map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn open_first(
    attempts: &[&[&str]],
    mut run: impl FnMut(&[&str]) -> std::result::Result<(), String>,
) -> Result<()> {
    let mut stuck = false;
    for args in attempts {
        if stuck && !args.contains(&NEW_INSTANCE) {
            continue;
        }
        match run(args) {
            Ok(()) => return Ok(()),
            Err(cause) => {
                stuck |= cause.contains(APPLE_EVENT_TIMED_OUT);
                eprintln!("open {} failed: {cause}", args.join(" "));
            }
        }
    }
    Err(Error::Msg(SETTINGS_UNOPENED.to_owned()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FullDiskAccess {
    Granted,
    Denied,
    /// None of the probes exists or answers clearly.
    Unknown,
}

/// Asks the file system now, so the answer changes as soon as the user flips the switch in System
/// Settings. During `tauri dev` macOS judges the terminal that started the app, not the app.
pub fn full_disk_access() -> FullDiskAccess {
    let mut probes = vec![PathBuf::from(SYSTEM_TCC_DB)];
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        probes.extend(HOME_PROBES.iter().map(|p| home.join(p)));
    }
    probe(&probes)
}

fn probe(paths: &[PathBuf]) -> FullDiskAccess {
    paths
        .iter()
        .find_map(|path| classify(&open(path)))
        .unwrap_or(FullDiskAccess::Unknown)
}

fn open(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::read_dir(path).map(drop)
    } else {
        File::open(path).map(drop)
    }
}

/// `None` when this probe cannot tell, so the next one is tried.
fn classify(outcome: &io::Result<()>) -> Option<FullDiskAccess> {
    match outcome {
        Ok(()) => Some(FullDiskAccess::Granted),
        Err(err) if err.raw_os_error() == Some(EPERM) => Some(FullDiskAccess::Denied),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn given_a_readable_probe_when_checked_then_access_is_granted() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("db"), b"x").unwrap();
        assert_eq!(
            probe(&[tmp.path().join("missing"), tmp.path().join("db")]),
            FullDiskAccess::Granted
        );
        assert_eq!(probe(&[tmp.path().to_path_buf()]), FullDiskAccess::Granted);
    }

    #[test]
    fn given_only_missing_or_unix_locked_probes_when_checked_then_access_is_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        let locked = tmp.path().join("locked");
        fs::write(&locked, b"x").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let answer = probe(&[tmp.path().join("missing"), locked.clone()]);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(answer, FullDiskAccess::Unknown);
    }

    #[test]
    fn given_a_privacy_refusal_when_classified_then_access_is_denied() {
        let refused = Err(io::Error::from_raw_os_error(EPERM));
        assert_eq!(classify(&refused), Some(FullDiskAccess::Denied));
        let unix = Err(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(classify(&unix), None);
    }

    #[test]
    fn given_a_settings_app_that_answers_when_opened_then_the_full_disk_access_list_is_asked_once()
    {
        let mut calls = Vec::new();
        let answer = open_first(&SETTINGS_ATTEMPTS, |args| {
            calls.push(args.join(" "));
            Ok(())
        });
        assert!(answer.is_ok());
        assert_eq!(calls, [FULL_DISK_ACCESS_PANE]);
    }

    #[test]
    fn given_a_settings_app_that_does_not_answer_when_opened_then_a_fresh_one_is_started() {
        let mut calls = Vec::new();
        let answer = open_first(&SETTINGS_ATTEMPTS, |args| {
            calls.push(args.join(" "));
            if args.contains(&"-n") {
                Ok(())
            } else {
                Err("exit status: 1: error -1712".to_owned())
            }
        });
        assert!(answer.is_ok());
        assert_eq!(
            calls,
            [
                FULL_DISK_ACCESS_PANE.to_owned(),
                format!("-n -b {SYSTEM_SETTINGS} {FULL_DISK_ACCESS_PANE}")
            ]
        );
    }

    #[test]
    fn given_a_pane_the_settings_app_refuses_when_opened_then_the_legacy_pane_is_tried_next() {
        let mut calls = Vec::new();
        let answer = open_first(&SETTINGS_ATTEMPTS, |args| {
            calls.push(args.join(" "));
            if args == [LEGACY_FULL_DISK_ACCESS_PANE] {
                Ok(())
            } else {
                Err("exit status: 1".to_owned())
            }
        });
        assert!(answer.is_ok());
        assert_eq!(calls, [FULL_DISK_ACCESS_PANE, LEGACY_FULL_DISK_ACCESS_PANE]);
    }

    #[test]
    fn given_every_attempt_failing_when_opened_then_the_error_says_where_to_go_by_hand() {
        let mut tries = 0;
        let answer = open_first(&SETTINGS_ATTEMPTS, |_| {
            tries += 1;
            Err("exit status: 1".to_owned())
        });
        assert_eq!(tries, SETTINGS_ATTEMPTS.len());
        assert_eq!(answer.unwrap_err().to_string(), SETTINGS_UNOPENED);
    }
}
