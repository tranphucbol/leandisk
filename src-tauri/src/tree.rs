//! The scanned folder as a flat arena. Children of a node sit next to each other, so a node needs
//! only its first child and a count, and a whole disk fits in one list of records.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::arena::{Arena, Record};
use crate::builds::worktrees::Listed;
use crate::error::{Error, Result};

pub const NONE: u32 = u32::MAX;
pub const ROOT: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum Kind {
    Dir,
    File,
    Link,
    Other,
    /// Blocks a clone family shares, placed by the scanner. Not a path: it cannot be opened,
    /// revealed or deleted, and it frees only when every member is deleted.
    Shared,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::Dir, Kind::File, Kind::Link, Kind::Other, Kind::Shared];

    pub(crate) fn files(self) -> u32 {
        u32::from(!matches!(self, Kind::Dir | Kind::Shared))
    }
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
    arena: Arena,
    /// The `Kind::Shared` node of each folder that has one. The scan knows them only once every
    /// folder is written, so they are not next to the folder's other children.
    shared: HashMap<u32, u32>,
    /// What `build_files` listed: these are deleted only while no program uses them.
    pub suggested: HashSet<u32>,
    /// The worktrees among them, each with what it held that git does not have.
    pub worktrees: HashMap<u32, Listed>,
}

impl Tree {
    /// Expects every record after its parent, the children of a folder next to each other, and the
    /// `Kind::Shared` nodes last. Adds each record to its parent, from the last one back, so a
    /// folder's total is complete by the time it is added to its own parent.
    pub fn new(generation: u64, root_path: PathBuf, mut arena: Arena) -> Tree {
        let mut shared = HashMap::new();
        let records = arena.records_mut();
        for id in (ROOT + 1..records.len() as u32).rev() {
            let record = records[id as usize];
            let parent = &mut records[record.parent as usize];
            parent.size += record.size;
            parent.files += record.files;
            if record.kind == Kind::Shared as u8 {
                shared.insert(record.parent, id);
            } else {
                parent.first_child = id;
                parent.child_count += 1;
            }
        }
        Tree {
            generation,
            root_path,
            arena,
            shared,
            suggested: HashSet::new(),
            worktrees: HashMap::new(),
        }
    }

    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    pub fn node_count(&self) -> usize {
        self.arena.records().len()
    }

    fn at(&self, id: u32) -> &Record {
        &self.arena.records()[id as usize]
    }

    fn at_mut(&mut self, id: u32) -> &mut Record {
        &mut self.arena.records_mut()[id as usize]
    }

    pub(crate) fn live_children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let records = self.arena.records();
        let e = &records[id as usize];
        (e.first_child..e.first_child + e.child_count)
            .chain(self.shared.get(&id).copied())
            .filter(move |&c| records[c as usize].removed == 0)
    }

    fn sorted_children(&self, id: u32) -> Vec<u32> {
        let mut kids: Vec<u32> = self.live_children(id).collect();
        kids.sort_by_key(|&k| Reverse(self.at(k).size));
        kids
    }

    /// The node itself when it is still there, else the closest ancestor that is.
    pub fn resolve(&self, id: u32) -> Result<u32> {
        if id as usize >= self.node_count() {
            return Err(Error::NotFound(id));
        }
        let mut resolved = id;
        let mut cur = id;
        while cur != NONE {
            let e = self.at(cur);
            if e.removed != 0 {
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
            self.name(id).to_string_lossy().into_owned()
        }
    }

    pub fn path(&self, id: u32) -> PathBuf {
        let mut names = Vec::new();
        let mut cur = id;
        while cur != ROOT && cur != NONE {
            let e = self.at(cur);
            names.push(self.name(cur));
            cur = e.parent;
        }
        let mut path = self.root_path.clone();
        for name in names.into_iter().rev() {
            path.push(name);
        }
        path
    }

    pub(crate) fn name(&self, id: u32) -> &OsStr {
        OsStr::from_bytes(self.arena.name(self.at(id).name))
    }

    /// The live node at `path`, when the scan covers it.
    pub(crate) fn find(&self, path: &Path) -> Option<u32> {
        let mut id = ROOT;
        for part in path.strip_prefix(&self.root_path).ok()?.components() {
            id = self
                .live_children(id)
                .find(|&c| self.name(c) == part.as_os_str())?;
        }
        Some(id)
    }

    /// Whether anything below `id` is called `name`.
    pub(crate) fn holds(&self, id: u32, name: &str) -> bool {
        let mut stack: Vec<u32> = self.live_children(id).collect();
        while let Some(id) = stack.pop() {
            if self.name(id) == name {
                return true;
            }
            stack.extend(self.live_children(id));
        }
        false
    }

    pub fn size(&self, id: u32) -> u64 {
        self.at(id).size
    }

    pub fn files(&self, id: u32) -> u64 {
        u64::from(self.at(id).files)
    }

    pub fn kind(&self, id: u32) -> Kind {
        Kind::ALL[self.at(id).kind as usize]
    }

    pub fn parent(&self, id: u32) -> u32 {
        self.at(id).parent
    }

    /// `depth` levels below `id`; children smaller than `min_size` or past `cap` are folded into
    /// one `rest` so a chart never gets more slices than it can draw.
    pub fn view(&self, id: u32, depth: u32, min_size: u64, cap: usize) -> Result<NodeView> {
        let id = self.resolve(id)?;
        Ok(self.view_inner(id, depth, min_size, cap))
    }

    fn view_inner(&self, id: u32, depth: u32, min_size: u64, cap: usize) -> NodeView {
        let e = self.at(id);
        let mut view = NodeView {
            id,
            name: self.display_name(id),
            size: e.size,
            files: u64::from(e.files),
            kind: self.kind(id),
            child_count: 0,
            children: None,
            rest: None,
        };
        if view.kind != Kind::Dir {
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
            let size = self.at(k).size;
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
        let e = self.at(id);
        let mut ancestors = Vec::new();
        let mut cur = id;
        while cur != NONE {
            ancestors.push(Crumb {
                id: cur,
                name: self.display_name(cur),
            });
            cur = self.at(cur).parent;
        }
        ancestors.reverse();
        Ok(NodeInfo {
            id,
            name: self.display_name(id),
            path: self.path(id).to_string_lossy().into_owned(),
            size: e.size,
            files: u64::from(e.files),
            kind: self.kind(id),
            child_count: self.live_children(id).count() as u32,
            ancestors,
        })
    }

    pub(crate) fn row(&self, id: u32) -> FileRow {
        let e = self.at(id);
        FileRow {
            id,
            name: self.display_name(id),
            path: self.path(id).to_string_lossy().into_owned(),
            size: e.size,
            files: u64::from(e.files),
            kind: self.kind(id),
        }
    }

    /// Calls `visit` for every live node under `under`, the node itself excluded.
    pub(crate) fn walk(&self, under: u32, mut visit: impl FnMut(u32, &Record)) {
        let mut stack: Vec<u32> = self.live_children(under).collect();
        while let Some(id) = stack.pop() {
            let e = self.at(id);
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
            if !matches!(self.kind(id), Kind::Dir | Kind::Shared) {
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
            if self.kind(id) != Kind::Shared && matcher.matches(self.name(id).as_bytes()) {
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
                let e = self.at_mut(id);
                e.removed = 1;
                (e.size, e.files)
            };
            let mut cur = self.at(id).parent;
            while cur != NONE {
                let e = self.at_mut(cur);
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
                let mut cur = self.at(id).parent;
                while cur != NONE {
                    if set.contains(&cur) {
                        return false;
                    }
                    cur = self.at(cur).parent;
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
    use crate::arena::{Block, Writer};

    fn add(out: &Writer, parent: u32, entries: &[(&str, u64, Kind)]) -> u32 {
        let mut block = Block::default();
        for &(name, size, kind) in entries {
            block.push(parent, OsStr::new(name), size, kind);
        }
        out.append(block).unwrap()
    }

    fn sample() -> Tree {
        let out = Writer::default();
        let root = add(&out, NONE, &[("/r", 0, Kind::Dir)]);
        let a = add(
            &out,
            root,
            &[
                ("a", 0, Kind::Dir),
                ("note.md", 5, Kind::File),
                ("b", 0, Kind::Dir),
            ],
        );
        let c = add(&out, a + 2, &[("c", 0, Kind::Dir)]);
        add(
            &out,
            a,
            &[("small.txt", 10, Kind::File), ("big.mp4", 500, Kind::File)],
        );
        add(&out, c, &[("Movie.MP4", 300, Kind::File)]);
        add(&out, a, &[("Shared by clones", 50, Kind::Shared)]);
        Tree::new(1, PathBuf::from("/r"), out.finish().unwrap())
    }

    fn id_of(tree: &Tree, path: &str) -> u32 {
        (0..tree.node_count() as u32)
            .find(|&id| tree.path(id) == Path::new(path))
            .unwrap()
    }

    #[test]
    fn given_a_scan_when_made_a_tree_then_totals_add_up_and_children_are_sorted_by_size() {
        let tree = sample();
        let view = tree.view(ROOT, 1, 0, 100).unwrap();
        let names: Vec<_> = view.children.unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["a", "b", "note.md"]);
        assert_eq!(view.size, 865);
        assert_eq!(view.files, 4);
        let a = tree.view(id_of(&tree, "/r/a"), 1, 0, 100).unwrap();
        let kids: Vec<_> = a.children.unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(kids, ["big.mp4", "Shared by clones", "small.txt"]);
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
