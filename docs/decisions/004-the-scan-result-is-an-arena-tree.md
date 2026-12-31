# 004: The scan result is an arena tree with u32 ids

Status: Accepted. Amended by 022, 023 and 024

## Decision

A finished scan becomes one `Tree` (`src-tauri/src/tree.rs`): flat arrays indexed by a `u32` node
id, where each node's children sit contiguously and are sorted by size, largest first. Node 0 is the
scan root. A node stores its name, not its path; a path is rebuilt by walking parents. The tree
carries the scan's generation, and every command that takes an id resolves it against the tree it
was issued for. Deleting removes ids from the tree in place and subtracts their sizes from every
ancestor; a removed id resolves to its nearest live ancestor.

The scanner builds a nested `Built` value while it walks, because parallel subtrees finish in any
order, and `Tree::from_built` flattens it once at the end.

## Rationale

A full disk is several million entries. A tree of `Rc<RefCell<Node>>` or boxed children costs a
pointer chase per child, an allocation per node and a full path string per node, and it cannot be
shared between threads without locking every node. Flat arrays keep a few dozen bytes per node,
make "largest children of X" a slice, and give the window a small stable handle (`u32`) instead of a
path it would have to send back. Sorting once at build time means every view, search and
largest-files query reads children already in order.

## Consequences

- Ids are only meaningful for one scan. The window must drop ids when a new `scan-done` arrives;
  the generation check makes a stale id fail or resolve rather than hit the wrong file.
- Removal keeps the arrays and flags nodes `removed`, so memory is not reclaimed until the next scan.
- Building costs a second pass and briefly holds both the `Built` tree and the arena.
- `u32` caps a scan at about four billion nodes, far above any real disk.
