//! Where a scan is kept: fixed-size records and the bytes of their names. A large scan goes to
//! temporary files while it runs, mapped into memory once it ends, so macOS loads the pages in use
//! and drops them when it needs the space (decisions 022, 023). Allowed `unsafe` for the one call
//! that maps a file.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::sync::OnceLock;

use bytemuck::{Pod, Zeroable};
use memmap2::{MmapMut, MmapOptions};
use parking_lot::Mutex;

use crate::error::{Error, Result};
use crate::tree::Kind;

/// Bytes written at a time. A scan with fewer never leaves memory.
const CHUNK: usize = 2 << 20;
/// Space the files must leave free on the disk; with less, the rest of the scan stays in memory.
const KEEP_FREE: u64 = 1 << 30;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct Record {
    pub size: u64,
    pub parent: u32,
    pub first_child: u32,
    pub child_count: u32,
    pub files: u32,
    pub name: Name,
    pub kind: u8,
    pub removed: u8,
}

/// Where a name's bytes are. Two halves, so that `Record` has no padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct Name {
    at: [u16; 2],
    len: u16,
}

impl Name {
    fn at(self) -> u32 {
        bytemuck::cast(self.at)
    }
}

enum Store<T> {
    Memory(Vec<T>),
    Mapped(MmapMut),
}

impl<T: Pod> Store<T> {
    fn all(&self) -> &[T] {
        match self {
            Store::Memory(items) => items,
            Store::Mapped(map) => bytemuck::cast_slice(map),
        }
    }

    fn all_mut(&mut self) -> &mut [T] {
        match self {
            Store::Memory(items) => items,
            Store::Mapped(map) => bytemuck::cast_slice_mut(map),
        }
    }
}

pub struct Arena {
    records: Store<Record>,
    names: Store<u8>,
}

impl Arena {
    pub fn records(&self) -> &[Record] {
        self.records.all()
    }

    pub fn records_mut(&mut self) -> &mut [Record] {
        self.records.all_mut()
    }

    pub fn name(&self, name: Name) -> &[u8] {
        let at = name.at() as usize;
        &self.names.all()[at..at + name.len as usize]
    }
}

/// Entries of one folder, which get ids next to each other.
#[derive(Default)]
pub struct Block {
    records: Vec<Record>,
    /// The records' names one after another; their offsets start at 0 until the block is appended.
    names: Vec<u8>,
}

impl Block {
    /// `size` is the entry's own. A folder's total is added up when the tree is made.
    pub fn push(&mut self, parent: u32, name: &OsStr, size: u64, kind: Kind) {
        let at = self.names.len() as u32;
        self.names.extend_from_slice(name.as_bytes());
        self.records.push(Record {
            size,
            parent,
            first_child: 0,
            child_count: 0,
            files: kind.files(),
            name: Name {
                at: bytemuck::cast(at),
                // macOS allows no path over 1024 bytes.
                len: name.len() as u16,
            },
            kind: kind as u8,
            removed: 0,
        });
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }
}

/// Takes blocks from every scan thread at once.
pub struct Writer {
    records: Spool<Record>,
    names: Spool<u8>,
}

impl Default for Writer {
    fn default() -> Writer {
        Writer::with_chunk(CHUNK)
    }
}

impl Writer {
    fn with_chunk(bytes: usize) -> Writer {
        Writer {
            records: Spool::new(bytes),
            names: Spool::new(bytes),
        }
    }

    /// Returns the id of the block's first record; the others follow it.
    pub fn append(&self, mut block: Block) -> Result<u32> {
        let too_large = |_| Error::Msg("The folder holds too many files to show".into());
        let base = self.names.append(&block.names);
        u32::try_from(base + block.names.len()).map_err(too_large)?;
        for record in &mut block.records {
            record.name.at = bytemuck::cast(record.name.at() + base as u32);
        }
        let first = self.records.append(&block.records);
        u32::try_from(first + block.records.len()).map_err(too_large)?;
        Ok(first as u32)
    }

    pub fn finish(self) -> Result<Arena> {
        Ok(Arena {
            records: self.records.finish()?,
            names: self.names.finish()?,
        })
    }
}

/// A list that goes to a file one full chunk at a time.
struct Spool<T> {
    chunk: usize,
    filling: Mutex<Filling<T>>,
    /// Made for the first full chunk; `None` inside when it could not be.
    file: OnceLock<Option<File>>,
    /// Chunks the disk had no room for or refused, by the index of their first item.
    kept: Mutex<Vec<(usize, Vec<T>)>>,
}

struct Filling<T> {
    start: usize,
    items: Vec<T>,
}

impl<T: Pod> Spool<T> {
    fn new(chunk_bytes: usize) -> Spool<T> {
        Spool {
            chunk: chunk_bytes / size_of::<T>(),
            filling: Mutex::new(Filling {
                start: 0,
                items: Vec::new(),
            }),
            file: OnceLock::new(),
            kept: Mutex::default(),
        }
    }

    /// Returns the index of the first item.
    fn append(&self, items: &[T]) -> usize {
        let (first, full) = {
            let mut filling = self.filling.lock();
            let first = filling.start + filling.items.len();
            filling.items.extend_from_slice(items);
            let full = (filling.items.len() >= self.chunk).then(|| {
                let start = filling.start;
                let full = std::mem::replace(&mut filling.items, Vec::with_capacity(self.chunk));
                filling.start += full.len();
                (start, full)
            });
            (first, full)
        };
        if let Some((start, items)) = full {
            self.put(start, items);
        }
        first
    }

    fn put(&self, start: usize, items: Vec<T>) {
        let bytes: &[u8] = bytemuck::cast_slice(&items);
        let file = self.file.get_or_init(|| tempfile::tempfile().ok());
        let written = file.as_ref().is_some_and(|file| {
            has_room(file, bytes.len()) && file.write_all_at(bytes, offset::<T>(start)).is_ok()
        });
        if !written {
            self.kept.lock().push((start, items));
        }
    }

    fn finish(self) -> Result<Store<T>> {
        let Filling { start, items } = std::mem::replace(
            &mut *self.filling.lock(),
            Filling {
                start: 0,
                items: Vec::new(),
            },
        );
        if start == 0 {
            return Ok(Store::Memory(items));
        }
        let len = start + items.len();
        self.put(start, items);
        let file = self.file.into_inner().flatten();
        let mut kept = self.kept.into_inner();
        if kept.is_empty()
            && let Some(file) = &file
            && let Ok(map) = map(file, len * size_of::<T>())
        {
            return Ok(Store::Mapped(map));
        }
        // What the disk did take is read back rather than losing the scan.
        kept.sort_unstable_by_key(|&(start, _)| start);
        kept.push((len, Vec::new()));
        let mut all = vec![T::zeroed(); len];
        let mut at = 0;
        for (start, items) in kept {
            if let Some(file) = &file
                && at < start
            {
                let gap = bytemuck::cast_slice_mut(&mut all[at..start]);
                file.read_exact_at(gap, offset::<T>(at))?;
            }
            at = start + items.len();
            all[start..at].copy_from_slice(&items);
        }
        Ok(Store::Memory(all))
    }
}

fn offset<T>(index: usize) -> u64 {
    (index * size_of::<T>()) as u64
}

fn has_room(file: &File, bytes: usize) -> bool {
    rustix::fs::fstatvfs(file)
        .is_ok_and(|disk| disk.f_bavail.saturating_mul(disk.f_frsize) >= KEEP_FREE + bytes as u64)
}

/// Changes go to the file, so a page that was changed can leave memory like any other.
fn map(file: &File, len: usize) -> io::Result<MmapMut> {
    // SAFETY: the file has no name and its only descriptor is ours, so nothing else can write to it
    // or cut it short while it is mapped, and it already holds `len` bytes.
    unsafe { MmapOptions::new().len(len).map_mut(file) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 3] = ["index.js", "tên có dấu", "a"];
    /// Four records.
    const SMALL_CHUNK: usize = 4 * size_of::<Record>();

    fn append(w: &Writer, count: u32) -> u32 {
        let mut block = Block::default();
        for i in 0..count {
            let name = NAMES[i as usize % 3];
            block.push(count, OsStr::new(name), u64::from(i), Kind::File);
        }
        w.append(block).unwrap()
    }

    fn assert_holds(arena: &Arena, first: u32, count: u32) {
        for i in 0..count {
            let r = arena.records()[(first + i) as usize];
            assert_eq!((r.parent, r.size), (count, u64::from(i)));
            assert_eq!(arena.name(r.name), NAMES[i as usize % 3].as_bytes());
        }
    }

    #[test]
    fn given_less_than_a_chunk_when_finished_then_it_stays_in_memory() {
        let w = Writer::default();
        let first = append(&w, 10);
        let arena = w.finish().unwrap();
        assert!(matches!(arena.records, Store::Memory(_)));
        assert_holds(&arena, first, 10);
    }

    #[test]
    fn given_blocks_from_many_threads_when_finished_then_each_is_whole_and_can_change() {
        let w = Writer::with_chunk(SMALL_CHUNK);
        let firsts: Vec<(u32, u32)> = std::thread::scope(|s| {
            let threads: Vec<_> = (1..9)
                .map(|n| {
                    let w = &w;
                    s.spawn(move || (0..50).map(|_| (append(w, n), n)).collect::<Vec<_>>())
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect()
        });
        let mut arena = w.finish().unwrap();
        assert!(matches!(arena.records, Store::Mapped(_)));
        assert!(matches!(arena.names, Store::Mapped(_)));
        assert_eq!(arena.records().len(), 50 * (1..9).sum::<usize>());
        for (first, count) in firsts {
            assert_holds(&arena, first, count);
        }
        arena.records_mut()[7].size = 5;
        assert_eq!(arena.records()[7].size, 5);
    }

    #[test]
    fn given_a_disk_that_stops_taking_writes_when_finished_then_nothing_is_lost() {
        let on_disk = tempfile::NamedTempFile::new().unwrap();
        let mut w = Writer::with_chunk(SMALL_CHUNK);
        w.records.file = OnceLock::from(Some(on_disk.reopen().unwrap()));
        let written = append(&w, 6);
        assert!(w.records.kept.lock().is_empty());
        w.records.file = OnceLock::from(Some(File::open(on_disk.path()).unwrap()));
        let refused = append(&w, 5);
        assert_eq!(w.records.kept.lock().len(), 1);

        let arena = w.finish().unwrap();
        assert!(matches!(arena.records, Store::Memory(_)));
        assert_holds(&arena, written, 6);
        assert_holds(&arena, refused, 5);
    }

    #[test]
    fn given_more_than_the_disk_can_take_when_asked_then_there_is_no_room() {
        let file = tempfile::tempfile().unwrap();
        assert!(!has_room(&file, 1 << 60));
    }
}
