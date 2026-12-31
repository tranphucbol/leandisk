//! The finished scans the window can go back to without reading the disk again (decision 024).

use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::tree::Tree;

/// Scans kept besides the one shown. A whole disk takes a few hundred MB of temporary files.
const MOST_KEPT: usize = 3;

#[derive(Default)]
pub struct Trees {
    shown: Option<Tree>,
    /// The one put away last comes last.
    kept: Vec<Tree>,
}

impl Trees {
    pub fn shown(&self) -> Result<&Tree> {
        self.shown.as_ref().ok_or(Error::NoScan)
    }

    pub fn put_away(&mut self) {
        self.kept.extend(self.shown.take());
    }

    /// Shows a scan that just finished. It replaces an earlier one of the same folder.
    pub fn add(&mut self, tree: Tree) {
        self.put_away();
        self.kept.retain(|t| t.root_path() != tree.root_path());
        let spare = self.kept.len().saturating_sub(MOST_KEPT);
        self.kept.drain(..spare);
        self.shown = Some(tree);
    }

    /// Leaves everything as it is when that scan is no longer kept.
    pub fn show(&mut self, generation: u64) -> Result<()> {
        if self.shown().is_ok_and(|t| t.generation == generation) {
            return Ok(());
        }
        let found = self.kept.iter().position(|t| t.generation == generation);
        let tree = self.kept.remove(found.ok_or(Error::NotKept)?);
        self.put_away();
        self.shown = Some(tree);
        Ok(())
    }

    pub fn get_mut(&mut self, generation: u64) -> Option<&mut Tree> {
        self.shown
            .iter_mut()
            .chain(&mut self.kept)
            .find(|t| t.generation == generation)
    }

    pub fn kept(&self) -> Vec<u64> {
        self.kept.iter().map(|t| t.generation).collect()
    }

    /// Drops deleted paths from every scan holding them, and the scans of folders that went.
    pub fn forget(&mut self, deleted: &[PathBuf]) {
        self.kept
            .retain(|t| !deleted.iter().any(|path| t.root_path().starts_with(path)));
        for tree in self.shown.iter_mut().chain(&mut self.kept) {
            let ids: Vec<u32> = deleted.iter().filter_map(|path| tree.find(path)).collect();
            tree.remove(&ids);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Progress, scan};
    use crate::tree::ROOT;
    use std::path::Path;

    fn tree(generation: u64, root: &Path) -> Tree {
        let s = scan(root, &Progress::default()).unwrap();
        Tree::new(generation, s.root, s.arena)
    }

    fn folders(names: &[&str]) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        for name in names {
            std::fs::create_dir_all(tmp.path().join(name)).unwrap();
            std::fs::write(tmp.path().join(name).join("f.bin"), vec![1u8; 50_000]).unwrap();
        }
        tmp
    }

    #[test]
    fn given_two_scans_when_the_first_is_shown_again_then_the_second_is_kept() {
        let tmp = folders(&["a", "b"]);
        let mut trees = Trees::default();
        trees.add(tree(1, &tmp.path().join("a")));
        trees.add(tree(2, &tmp.path().join("b")));
        assert_eq!(trees.kept(), [1]);

        trees.show(1).unwrap();
        assert_eq!(trees.shown().unwrap().generation, 1);
        assert_eq!(trees.kept(), [2]);

        assert!(trees.show(9).is_err());
        assert_eq!(trees.shown().unwrap().generation, 1);
    }

    #[test]
    fn given_a_folder_scanned_again_when_added_then_only_the_new_scan_stays() {
        let tmp = folders(&["a"]);
        let mut trees = Trees::default();
        trees.add(tree(1, tmp.path()));
        trees.add(tree(2, tmp.path()));
        assert!(trees.kept().is_empty());
        assert_eq!(trees.shown().unwrap().generation, 2);
    }

    #[test]
    fn given_more_scans_than_are_kept_when_added_then_the_oldest_goes() {
        let names = ["a", "b", "c", "d", "e"];
        let tmp = folders(&names);
        let mut trees = Trees::default();
        for (name, generation) in names.iter().zip(1..) {
            trees.add(tree(generation, &tmp.path().join(name)));
        }
        assert_eq!(trees.kept(), [2, 3, 4]);
    }

    #[test]
    fn given_overlapping_scans_when_a_folder_is_deleted_then_every_scan_drops_it() {
        let tmp = folders(&["a/x", "a/y"]);
        let root = tmp.path().canonicalize().unwrap();
        let mut trees = Trees::default();
        trees.add(tree(1, &root));
        trees.add(tree(2, &root.join("a/x")));
        trees.add(tree(3, &root.join("a")));
        let before = trees.get_mut(1).unwrap().size(ROOT);

        trees.forget(&[root.join("a/x")]);

        assert_eq!(trees.kept(), [1], "the scan of the deleted folder goes too");
        assert!(trees.shown().unwrap().find(&root.join("a/x")).is_none());
        let whole = trees.get_mut(1).unwrap();
        assert!(whole.find(&root.join("a/x")).is_none());
        assert!(whole.find(&root.join("a/y")).is_some());
        assert!(before - whole.size(ROOT) >= 50_000);
    }
}
