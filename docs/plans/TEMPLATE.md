# Plan template

Copy this file to `docs/plans/NNN-<change>.md` and replace every _italic guidance line_. Delete
sections that genuinely do not apply — an empty heading is worse than no heading.

Rules every plan follows:

- **Point at code.** Every claim about current behaviour cites `src-tauri/src/scan.rs:line`. A plan that
  says "the retry ignores timeouts" without a line number cannot be checked. The cites come from one
  `explore` subagent's map (the brief in `AGENTS.md`), not from paging through files.
- **Decide, don't survey.** The Decisions table holds rulings, not options. If a choice is still
  open, the plan is not ready.
- **Name the consequences.** Anything that changes existing behaviour, weakens a guarantee, changes a
  command or event the window calls, or was chosen without asking gets called out by name before the
  phases start.
- **Phases land green.** Each phase is independently shippable with `bun run check` clean. A phase that
  only adds a field nothing reads belongs in the phase that reads it.
- **Write the test names.** Listing the `given_x_when_y_then_z` cases up front is the cheapest scope check
  there is.
- **Keep it honest after the fact.** Update `Status:` and append the deviations when the work lands.
  The plan is a record, not a pitch.

---

# Plan: _short imperative title_

Status: _`not started` / `in progress` / `done`. When done, one paragraph on how reality differed
from the sketch — signature changes, files that moved, docs that live elsewhere. Details go in
"Deviations taken while implementing"; this is the headline._

Ticket: _the issue link, if any_

## The issue

_Two or three paragraphs. What does the app do today, what does it fail to do, and how does that
failure present to the user? Prefer the observable symptom ("scanning / shows ~/Documents twice") over
the abstract gap._

_If a real folder, scan or log line drives this, name it. A plan grounded in a concrete case
is much harder to over-build._

## Why nothing happens today

_Only when the feature "already looks configured but silently does nothing". For a green-field
addition, skip this section — the intro paragraphs are enough._

| #   | Cause                                         |
| --- | --------------------------------------------- |
| 1   | _`fn()` (`src-tauri/src/scan.rs:30`) does A but not B_ |
| 2   | _..._                                         |

_Then any adjacent facts that shape the design but are not themselves causes._

## Decisions

| #   | Decision                                                                                                   |
| --- | ---------------------------------------------------------------------------------------------------------- |
| 1   | _One ruling per row. Present tense, stated as the new behaviour, with the reason attached when not obvious_ |
| 2   | _..._                                                                                                      |

_A ruling that a future reader would reopen also gets a record in `docs/decisions/`. A ruling that
contradicts an existing record or a domain-doc invariant `(decision NNN)` names it here, and its
record reverses or amends that one._

### Consequences worth naming

_A short bolded lead-in per consequence, then the explanation._

**_This is a behaviour change._** _What used to happen, what will happen, who it breaks, and what
the escape hatch is (a feature flag, a config key, a version gate)._

**_This changes the bridge._** _Which command or event in `src-tauri/src/commands.rs` changes shape,
and that `src/api.ts` changes with it._

**_This touches the user's files._** _What can now be deleted, moved or opened, and what stops it
from reaching the scan root or anything outside the basket._

**_This changes what a size means._** _Whether totals still match `du -skx` on the same folder
(decision 005), and how the difference is explained when they do not._

**_This default was chosen without asking._** _State it so the reader can object._

---

## Phase 0 — _the smallest change that unblocks the rest_

_Per file, bullets of what changes. New types and functions get their signature inline:_

```rust
pub fn delete_from(tree: &SharedTree, ids: &[u32], permanent: bool) -> Result<DeleteReport>
```

- _Behaviour bullets: what it replaces, what happens on the empty case, which typed error is raised
  and what it tells the caller to do._
- _Named constants instead of literals, per `AGENTS.md`._

_Where several files each get one job, a table reads better than prose:_

| File                  | Responsibility                                |
| --------------------- | --------------------------------------------- |
| `src-tauri/src/scan.rs`    | _one sentence, plus the failure mode it owns_ |

_Where behaviour has cases, tabulate them — this is also the test matrix:_

| Situation | Result          |
| --------- | --------------- |
| _..._     | _error X, no state change_ |

## Phase 1 — _..._

## Phase _n_ — Tests, config, docs

_Always the last phase._

New cases:

`given_x_when_y_then_z`,
`...`.

_Docs: which decision record, which section of `AGENTS.md` or the local-testing skill gains what.
Name the section, not just the file._

Every phase ends with `bun run check` green.

---

## Live test

_Filled in by whoever implements the plan. Run the app (`bun run tauri dev`) and exercise every
behaviour the plan adds through the window, on a throwaway folder for anything that deletes (the
local-testing skill says how). Save screenshots, `scan` example output and log lines per scenario
to `docs/evidence/NNN/` and list them here:_

| #   | Scenario                     | Environment       | Result                               | Evidence                     |
| --- | ---------------------------- | ----------------- | ------------------------------------ | ---------------------------- |
| 1   | _what was called, with what_ | _dev / debug build_ | _pass, or the bug found and the fix_ | `docs/evidence/NNN/01-….md`  |

_Bugs found here are fixed before the plan is marked done, each with a regression test named in the
row._

---

## Deviations taken while implementing

_Added as the work lands, numbered, each with a bolded one-line claim then the reasoning. A deviation
is not an apology — it is the reason the next reader should not "fix" the code back to what the plan
said._

**1. _What actually happened._** _Why the plan's version was wrong or unshippable._

---

## Out of scope

- _Adjacent thing a reader will assume is included, and the one-line reason it is not._
