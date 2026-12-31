//! The scanned folder as a flat arena. Children of a node sit next to each other, so a node needs
//! only its first child and a count, and a whole disk fits in one `Vec`.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};

pub const NONE: u32 = u32::MAX;
pub const ROOT: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Dir,
    File,
    Link,
    Other,
    /// Blocks a clone family shares, placed by the scanner. Not a path: it cannot be opened,
    /// revealed or deleted, and it frees only when every member is deleted.
    Shared,
}

/// What the scanner builds before the tree is laid out flat.
#[derive(Debug)]
pub struct Built {
    pub name: OsString,
    pub size: u64,
    pub files: u64,
    pub kind: Kind,
    pub children: Vec<Built>,
}

struct Entry {
    name: Box<OsStr>,
    parent: u32,
    first_child: u32,
    child_count: u32,
    size: u64,
    files: u64,
    kind: Kind,
    removed: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Rest {
    pub size: u64,
    pub count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeView {
    pub id: u32,
    pub name: String,
    pub size: u64,
    pub files: u64,
    pub kind: Kind,
    pub child_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<NodeView>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
}

#[derive(Debug, Serialize)]
pub struct Crumb {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfo {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub files: u64,
    pub kind: Kind,
    pub child_count: u32,
    pub ancestors: Vec<Crumb>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRow {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub files: u64,
    pub kind: Kind,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub total: u64,
    pub rows: Vec<FileRow>,
}

pub struct Tree {
    pub generation: u64,
    root_path: PathBuf,
    entries: Vec<Entry>,
}

impl Tree {
    pub fn from_built(generation: u64, root_path: PathBuf, root: Built, capacity: usize) -> Tree {
        let mut entries = Vec::with_capacity(capacity.max(1));
        entries.push(Entry {
            name: root.name.into_boxed_os_str(),
            parent: NONE,
            first_child: 0,
            child_count: 0,
            size: root.size,
            files: root.files,
            kind: root.kind,
            removed: false,
        });
        let mut queue = VecDeque::new();
        queue.push_back((ROOT, root.children));
        while let Some((parent, mut children)) = queue.pop_front() {
            children.sort_unstable_by_key(|c| Reverse(c.size));
            let first = entries.len() as u32;
            entries[parent as usize].first_child = first;
            entries[parent as usize].child_count = children.len() as u32;
            for child in children {
                let id = entries.len() as u32;
                entries.push(Entry {
                    name: child.name.into_boxed_os_str(),
                    parent,
                    first_child: 0,
                    child_count: 0,
                    size: child.size,
                    files: child.files,
                    kind: child.kind,
                    removed: false,
                });
                if !child.children.is_empty() {
                    queue.push_back((id, child.children));
                }
            }
        }
        Tree {
            generation,
            root_path,
            entries,
        }
    }

    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    pub fn node_count(&self) -> usize {
        self.entries.len()
    }

    fn entry(&self, id: u32) -> Result<&Entry> {
        self.entries.get(id as usize).ok_or(Error::NotFound(id))
    }

    fn live_children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let e = &self.entries[id as usize];
        (e.first_child..e.first_child + e.child_count)
            .filter(|&c| !self.entries[c as usize].removed)
    }

    fn sorted_children(&self, id: u32) -> Vec<u32> {
        // Sizes shrink after a delete, so the order laid down at scan time may be stale.
        let mut kids: Vec<u32> = self.live_children(id).collect();
        kids.sort_by_key(|&k| Reverse(self.entries[k as usize].size));
        kids
    }

    /// The node itself when it is still there, else the closest ancestor that is.
    pub fn resolve(&self, id: u32) -> Result<u32> {
        self.entry(id)?;
        let mut resolved = id;
        let mut cur = id;
        while cur != NONE {
            let e = &self.entries[cur as usize];
            if e.removed {
                resolved = e.parent;
            }
            cur = e.parent;
        }
        Ok(resolved)
    }

    pub fn is_live(&self, id: u32) -> bool {
        self.resolve(id).is_ok_and(|r| r == id)
    }

    fn display_name(&self, id: u32) -> String {
        if id == ROOT {
            self.root_path.to_string_lossy().into_owned()
        } else {
            self.entries[id as usize]
                .name
                .to_string_lossy()
                .into_owned()
        }
    }

    pub fn path(&self, id: u32) -> PathBuf {
        let mut names = Vec::new();
        let mut cur = id;
        while cur != ROOT && cur != NONE {
            let e = &self.entries[cur as usize];
            names.push(&*e.name);
            cur = e.parent;
        }
        let mut path = self.root_path.clone();
        for name in names.into_iter().rev() {
            path.push(name);
        }
        path
    }

    pub fn size(&self, id: u32) -> u64 {
        self.entries[id as usize].size
    }

    pub fn files(&self, id: u32) -> u64 {
        self.entries[id as usize].files
    }

    pub fn kind(&self, id: u32) -> Kind {
        self.entries[id as usize].kind
    }

    pub fn parent(&self, id: u32) -> u32 {
        self.entries[id as usize].parent
    }

    /// `depth` levels below `id`; children smaller than `min_size` or past `cap` are folded into
    /// one `rest` so a chart never gets more slices than it can draw.
    pub fn view(&self, id: u32, depth: u32, min_size: u64, cap: usize) -> Result<NodeView> {
        let id = self.resolve(id)?;
        Ok(self.view_inner(id, depth, min_size, cap))
    }

    fn view_inner(&self, id: u32, depth: u32, min_size: u64, cap: usize) -> NodeView {
        let e = &self.entries[id as usize];
        let mut view = NodeView {
            id,
            name: self.display_name(id),
            size: e.size,
            files: e.files,
            kind: e.kind,
            child_count: 0,
            children: None,
            rest: None,
        };
        if e.kind != Kind::Dir {
            return view;
        }
        let kids = self.sorted_children(id);
        view.child_count = kids.len() as u32;
        if depth == 0 || kids.is_empty() {
            return view;
        }
        let mut shown = Vec::new();
        let mut rest = Rest::default();
        for (i, &k) in kids.iter().enumerate() {
            let size = self.entries[k as usize].size;
            if i < cap && size >= min_size {
                shown.push(self.view_inner(k, depth - 1, min_size, cap));
            } else {
                rest.size += size;
                rest.count += 1;
            }
        }
        view.children = Some(shown);
        if rest.count > 0 {
            view.rest = Some(rest);
        }
        view
    }

    pub fn info(&self, id: u32) -> Result<NodeInfo> {
        let id = self.resolve(id)?;
        let e = &self.entries[id as usize];
        let mut ancestors = Vec::new();
        let mut cur = id;
        while cur != NONE {
            ancestors.push(Crumb {
                id: cur,
                name: self.display_name(cur),
            });
            cur = self.entries[cur as usize].parent;
        }
        ancestors.reverse();
        Ok(NodeInfo {
            id,
            name: self.display_name(id),
            path: self.path(id).to_string_lossy().into_owned(),
            size: e.size,
            files: e.files,
            kind: e.kind,
            child_count: self.live_children(id).count() as u32,
            ancestors,
        })
    }

    fn row(&self, id: u32) -> FileRow {
        let e = &self.entries[id as usize];
        FileRow {
            id,
            name: self.display_name(id),
            path: self.path(id).to_string_lossy().into_owned(),
            size: e.size,
            files: e.files,
            kind: e.kind,
        }
    }

    /// Calls `visit` for every live node under `under`, the node itself excluded.
    fn walk(&self, under: u32, mut visit: impl FnMut(u32, &Entry)) {
        let mut stack: Vec<u32> = self.live_children(under).collect();
        while let Some(id) = stack.pop() {
            let e = &self.entries[id as usize];
            visit(id, e);
            if e.child_count > 0 {
                stack.extend(self.live_children(id));
            }
        }
    }

    fn top_rows(&self, heap: BinaryHeap<Reverse<(u64, u32)>>) -> Vec<FileRow> {
        let mut top: Vec<(u64, u32)> = heap.into_iter().map(|Reverse(t)| t).collect();
        top.sort_unstable_by(|a, b| b.cmp(a));
        top.into_iter().map(|(_, id)| self.row(id)).collect()
    }

    pub fn largest_files(&self, under: u32, limit: usize) -> Result<Vec<FileRow>> {
        let under = self.resolve(under)?;
        let mut heap = BinaryHeap::with_capacity(limit + 1);
        self.walk(under, |id, e| {
            if !matches!(e.kind, Kind::Dir | Kind::Shared) {
                push_top(&mut heap, limit, e.size, id);
            }
        });
        Ok(self.top_rows(heap))
    }

    pub fn search(&self, under: u32, query: &str, limit: usize) -> Result<SearchResult> {
        let under = self.resolve(under)?;
        let Some(matcher) = Matcher::parse(query) else {
            return Ok(SearchResult {
                total: 0,
                rows: Vec::new(),
            });
        };
        let mut heap = BinaryHeap::with_capacity(limit + 1);
        let mut total = 0;
        self.walk(under, |id, e| {
            if e.kind != Kind::Shared && matcher.matches(e.name.as_encoded_bytes()) {
                total += 1;
                push_top(&mut heap, limit, e.size, id);
            }
        });
        Ok(SearchResult {
            total,
            rows: self.top_rows(heap),
        })
    }

    /// Drops the ids from every total above them. Returns the ids actually removed.
    pub fn remove(&mut self, ids: &[u32]) -> Vec<u32> {
        let mut removed = Vec::new();
        for &id in ids {
            if id == ROOT || !self.is_live(id) {
                continue;
            }
            let (size, files) = {
                let e = &mut self.entries[id as usize];
                e.removed = true;
                (e.size, e.files)
            };
            let mut cur = self.entries[id as usize].parent;
            while cur != NONE {
                let e = &mut self.entries[cur as usize];
                e.size = e.size.saturating_sub(size);
                e.files = e.files.saturating_sub(files);
                cur = e.parent;
            }
            removed.push(id);
        }
        removed
    }

    /// Live ids with none of their ancestors also listed, so a folder and its contents are not
    /// deleted twice. The root is never a target.
    pub fn top_level(&self, ids: &[u32]) -> Vec<u32> {
        // The root has to leave the set first, or it would swallow every other id as its descendant.
        let set: HashSet<u32> = ids
            .iter()
            .copied()
            .filter(|&id| id != ROOT && self.is_live(id))
            .collect();
        let mut out: Vec<u32> = set
            .iter()
            .copied()
            .filter(|&id| {
                let mut cur = self.entries[id as usize].parent;
                while cur != NONE {
                    if set.contains(&cur) {
                        return false;
                    }
                    cur = self.entries[cur as usize].parent;
                }
                true
            })
            .collect();
        out.sort_unstable();
        out
    }
}

fn push_top(heap: &mut BinaryHeap<Reverse<(u64, u32)>>, limit: usize, size: u64, id: u32) {
    if limit == 0 {
        return;
    }
    if heap.len() < limit {
        heap.push(Reverse((size, id)));
    } else if heap.peek().is_some_and(|Reverse((s, _))| size > *s) {
        heap.pop();
        heap.push(Reverse((size, id)));
    }
}

enum Matcher {
    /// `.mp4` or `*.mp4`: the name ends with it.
    Suffix(Vec<u8>),
    /// Anything else: the name contains it.
    Contains(Vec<u8>),
}

impl Matcher {
    fn parse(query: &str) -> Option<Matcher> {
        let q = query.trim();
        if q.is_empty() {
            return None;
        }
        if let Some(ext) = q.strip_prefix('*') {
            return (!ext.is_empty()).then(|| Matcher::Suffix(ext.as_bytes().to_vec()));
        }
        if q.len() > 1 && q.starts_with('.') && !q[1..].contains('.') {
            return Some(Matcher::Suffix(q.as_bytes().to_vec()));
        }
        Some(Matcher::Contains(q.as_bytes().to_vec()))
    }

    fn matches(&self, name: &[u8]) -> bool {
        match self {
            Matcher::Suffix(s) => {
                name.len() >= s.len() && name[name.len() - s.len()..].eq_ignore_ascii_case(s)
            }
            Matcher::Contains(s) => name.windows(s.len()).any(|w| w.eq_ignore_ascii_case(s)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> Built {
        Built {
            name: name.into(),
            size,
            files: 1,
            kind: Kind::File,
            children: Vec::new(),
        }
    }

    fn dir(name: &str, children: Vec<Built>) -> Built {
        let size = children.iter().map(|c| c.size).sum();
        let files = children.iter().map(|c| c.files).sum();
        Built {
            name: name.into(),
            size,
            files,
            kind: Kind::Dir,
            children,
        }
    }

    fn sample() -> Tree {
        let root = dir(
            "/r",
            vec![
                dir(
                    "a",
                    vec![
                        file("big.mp4", 500),
                        file("small.txt", 10),
                        Built {
                            name: "Shared by clones".into(),
                            size: 50,
                            files: 0,
                            kind: Kind::Shared,
                            children: Vec::new(),
                        },
                    ],
                ),
                dir("b", vec![dir("c", vec![file("Movie.MP4", 300)])]),
                file("note.md", 5),
            ],
        );
        Tree::from_built(1, PathBuf::from("/r"), root, 0)
    }

    fn id_of(tree: &Tree, path: &str) -> u32 {
        (0..tree.node_count() as u32)
            .find(|&id| tree.path(id) == Path::new(path))
            .unwrap()
    }

    #[test]
    fn given_a_built_tree_when_flattened_then_children_are_sorted_by_size() {
        let tree = sample();
        let view = tree.view(ROOT, 1, 0, 100).unwrap();
        let names: Vec<_> = view.children.unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["a", "b", "note.md"]);
        assert_eq!(view.size, 865);
        assert_eq!(view.files, 4);
    }

    #[test]
    fn given_a_min_size_when_viewing_then_small_children_fold_into_rest() {
        let tree = sample();
        let view = tree.view(ROOT, 1, 100, 100).unwrap();
        assert_eq!(view.children.unwrap().len(), 2);
        let rest = view.rest.unwrap();
        assert_eq!((rest.size, rest.count), (5, 1));
    }

    #[test]
    fn given_a_node_when_removed_then_ancestors_shrink_and_it_resolves_to_its_parent() {
        let mut tree = sample();
        let big = id_of(&tree, "/r/a/big.mp4");
        let a = id_of(&tree, "/r/a");
        assert_eq!(tree.remove(&[big]), vec![big]);
        assert_eq!(tree.size(a), 60);
        assert_eq!(tree.size(ROOT), 365);
        assert_eq!(tree.resolve(big).unwrap(), a);
        let view = tree.view(ROOT, 1, 0, 100).unwrap();
        assert_eq!(view.children.unwrap()[0].name, "b");
    }

    #[test]
    fn given_a_folder_and_its_child_when_normalised_then_only_the_folder_stays() {
        let tree = sample();
        let a = id_of(&tree, "/r/a");
        let big = id_of(&tree, "/r/a/big.mp4");
        assert_eq!(tree.top_level(&[big, a, ROOT]), vec![a]);
    }

    #[test]
    fn given_an_extension_query_when_searching_then_case_is_ignored() {
        let tree = sample();
        let found = tree.search(ROOT, "*.mp4", 10).unwrap();
        assert_eq!(found.total, 2);
        assert_eq!(found.rows[0].path, "/r/a/big.mp4");
        assert_eq!(found.rows[1].path, "/r/b/c/Movie.MP4");
        assert_eq!(tree.search(ROOT, "movie", 10).unwrap().total, 1);
        assert_eq!(tree.search(ROOT, "shared", 10).unwrap().total, 0);
    }

    #[test]
    fn given_a_limit_when_listing_largest_files_then_the_biggest_come_first_and_shared_blocks_stay_out()
     {
        let tree = sample();
        let rows = tree.largest_files(ROOT, 3).unwrap();
        let sizes: Vec<_> = rows.iter().map(|r| r.size).collect();
        assert_eq!(sizes, [500, 300, 10]);
    }
}
