//! Mounted volumes and the usual folders a scan starts from.

use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sysinfo::Disks;

use crate::apfs;
use crate::error::{Error, Result};
use crate::scan::DATA_VOLUME;

/// Where OrbStack mounts its Docker data, in the home folder (decision 015).
const ORBSTACK_MOUNT: &str = "OrbStack";
/// The Docker volumes inside that mount, next to its containers and images.
const ORBSTACK_VOLUMES: &str = "docker/volumes";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total: u64,
    /// Free space; on APFS the container's, shared with its other volumes.
    pub available: u64,
    /// Space this volume uses, which a full scan of it comes close to: for `/` the System and Data
    /// volumes together. Not `total - available`, which on APFS also counts Preboot, VM and the
    /// rest of the container.
    pub used: u64,
    pub is_removable: bool,
    pub is_read_only: bool,
    /// Its files belong to another program: they can be scanned, never deleted (decision 015).
    pub browse_only: bool,
}

#[derive(Debug, Serialize)]
pub struct Place {
    pub name: String,
    pub path: String,
}

/// System helper mounts (Preboot, VM, Data behind `/`, devfs) are not something to clean up.
fn hidden(mount: &Path) -> bool {
    mount.starts_with("/System/Volumes")
        || mount.starts_with("/dev")
        || mount.starts_with("/private/var/vm")
}

pub fn list_volumes() -> Result<Vec<Volume>> {
    let disks = Disks::new_with_refreshed_list().map_err(|e| Error::Msg(e.to_string()))?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for disk in disks.iter() {
        let mount = disk.mount_point();
        if hidden(mount) || disk.total_space() == 0 || !seen.insert(mount.to_path_buf()) {
            continue;
        }
        let name = disk.name().to_string_lossy();
        out.push(Volume {
            name: if name.is_empty() {
                mount.to_string_lossy().into_owned()
            } else {
                name.into_owned()
            },
            mount_point: mount.to_string_lossy().into_owned(),
            file_system: disk.file_system().to_string_lossy().into_owned(),
            total: disk.total_space(),
            available: disk.available_space(),
            used: in_use(mount)
                .unwrap_or_else(|_| disk.total_space().saturating_sub(disk.available_space())),
            is_removable: disk.is_removable(),
            is_read_only: disk.is_read_only(),
            browse_only: false,
        });
    }
    out.extend(home().and_then(|home| docker_volumes(&home)));
    // The startup disk first, the rest by name.
    out.sort_by(|a, b| (a.mount_point != "/", &a.name).cmp(&(b.mount_point != "/", &b.name)));
    Ok(out)
}

/// Bytes in use on the volume mounted at `mount`; `/` adds the Data volume behind its firmlinks.
pub fn in_use(mount: &Path) -> std::io::Result<u64> {
    let mut used = apfs::volume_used(mount)?;
    if mount == Path::new("/") {
        used += apfs::volume_used(Path::new(DATA_VOLUME))?;
    }
    Ok(used)
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// OrbStack's Docker volumes, which `Disks` leaves out because their mount is NFS. `None` while
/// OrbStack is not running, when the mount point is an empty folder on the home folder's volume.
fn docker_volumes(home: &Path) -> Option<Volume> {
    let mount = home.join(ORBSTACK_MOUNT);
    if mount.metadata().ok()?.dev() == home.metadata().ok()?.dev() {
        return None;
    }
    let volumes = mount.join(ORBSTACK_VOLUMES);
    if !volumes.is_dir() {
        return None;
    }
    let space = apfs::volume_space(&mount).ok()?;
    Some(Volume {
        name: "Docker volumes".to_owned(),
        mount_point: volumes.to_string_lossy().into_owned(),
        file_system: "nfs".to_owned(),
        total: space.total,
        available: space.available,
        used: space.used,
        is_removable: false,
        is_read_only: false,
        browse_only: true,
    })
}

/// Whether deleting `path`, as a scan resolved it, would reach into Docker's data.
pub fn holds_docker_data(path: &Path) -> bool {
    home().is_some_and(|home| {
        let home = home.canonicalize().unwrap_or(home);
        touches_mount(path, &home.join(ORBSTACK_MOUNT))
    })
}

/// A folder above the mount counts too, since deleting it would descend into the mount.
fn touches_mount(path: &Path, mount: &Path) -> bool {
    path.starts_with(mount) || mount.starts_with(path)
}

pub fn quick_places() -> Vec<Place> {
    let home = home();
    let mut candidates = Vec::new();
    if let Some(home) = &home {
        candidates.push(("Home", home.clone()));
        for name in ["Desktop", "Documents", "Downloads", "Library"] {
            candidates.push((name, home.join(name)));
        }
    }
    candidates.push(("Applications", PathBuf::from("/Applications")));
    candidates
        .into_iter()
        .filter(|(_, path)| path.is_dir())
        .map(|(name, path)| Place {
            name: name.to_owned(),
            path: path.to_string_lossy().into_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_system_mounts_when_filtering_then_they_are_hidden() {
        assert!(hidden(Path::new("/System/Volumes/Data")));
        assert!(hidden(Path::new("/dev")));
        assert!(hidden(Path::new("/private/var/vm")));
        assert!(!hidden(Path::new("/")));
        assert!(!hidden(Path::new("/Volumes/Backup")));
    }

    #[test]
    fn given_this_mac_when_listing_volumes_then_the_startup_disk_comes_first() {
        let volumes = list_volumes().unwrap();
        assert_eq!(volumes.first().map(|v| v.mount_point.as_str()), Some("/"));
        let mut mounts: Vec<_> = volumes.iter().map(|v| &v.mount_point).collect();
        mounts.dedup();
        assert_eq!(mounts.len(), volumes.len());
    }

    #[test]
    fn given_the_startup_disk_when_asking_its_use_then_it_adds_the_data_volume() {
        let data = apfs::volume_used(Path::new(DATA_VOLUME)).unwrap();
        assert!(in_use(Path::new("/")).unwrap() > data);
    }

    #[test]
    fn given_an_orbstack_folder_that_is_not_mounted_when_listing_then_there_is_no_docker_row() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(docker_volumes(tmp.path()).is_none());
        std::fs::create_dir_all(tmp.path().join(ORBSTACK_MOUNT).join(ORBSTACK_VOLUMES)).unwrap();
        assert!(docker_volumes(tmp.path()).is_none());
    }

    #[test]
    fn given_the_orbstack_mount_when_checking_paths_then_all_inside_and_above_it_are_docker_data() {
        let mount = Path::new("/Users/me/OrbStack");
        for path in [
            "/Users/me/OrbStack",
            "/Users/me/OrbStack/docker/volumes/db",
            "/Users/me",
            "/Users",
        ] {
            assert!(touches_mount(Path::new(path), mount), "{path}");
        }
        for path in ["/Users/me/OrbStack2", "/Users/me/Documents"] {
            assert!(!touches_mount(Path::new(path), mount), "{path}");
        }
    }
}
