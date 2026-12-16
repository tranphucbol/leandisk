# 001: Decisions and plans live in docs

Status: Accepted

## Decision

Durable decisions are recorded one per file in `docs/decisions/`, from `TEMPLATE.md`, and indexed in
`docs/decisions/README.md`. Records are append-only: a changed ruling is a new record whose status
reverses or amends the old one.

Implementation plans are written from `docs/plans/TEMPLATE.md` as `docs/plans/NNN-<change>.md` and
end with a Live test section whose evidence goes to `docs/evidence/NNN/`. Plans and evidence stay
local: git ignores them, only `TEMPLATE.md` is tracked.

## Rationale

Agents and new contributors reopen settled choices when the reason lives only in a chat thread or a
commit message. A numbered record is cheap to write, cheap to cite from a review, and survives the
session that made the call. Plans make a change reviewable before it is written and record
afterwards how reality differed. The layout is copied from preman, which has run it since its first
record. Adopted 2026-12-16.

## Consequences

- `AGENTS.md` routes to both directories.
- Decisions made before this record are written down once (002 to 006) because the skeleton was
  built in one go; later ones are written when the choice is made.
- A plan written in one checkout is not visible in another clone; hand it over through the session
  that implements it.
