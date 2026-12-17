//! Mounted volumes and the usual folders a scan starts from.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sysinfo::Disks;

use crate::apfs;
use crate::error::{Error, Result};
use crate::scan::DATA_VOLUME;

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
        });
    }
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

pub fn quick_places() -> Vec<Place> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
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
}
