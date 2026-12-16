//! Whether macOS lets this app read the folders behind Full Disk Access. macOS has no public call
//! that answers it, so the check opens files that only Full Disk Access unlocks (decision 007).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// `EPERM` from `<sys/errno.h>`. Privacy protection (TCC) refuses with it; plain Unix permissions
/// refuse with `EACCES`, which says nothing about Full Disk Access.
const EPERM: i32 = 1;
/// World-readable on disk, so only privacy protection can refuse it. Present on every macOS.
const SYSTEM_TCC_DB: &str = "/Library/Application Support/com.apple.TCC/TCC.db";
/// Folders under the home folder that privacy protection guards, tried when the first is missing.
const HOME_PROBES: [&str; 2] = ["Library/Safari", "Library/Mail"];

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
}
