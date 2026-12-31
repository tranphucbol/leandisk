# 017: A scan opens on the Sunburst

Status: Accepted

## Decision

The window starts on the Sunburst (`useState<ViewName>("rings")` in `src/App.tsx`), so the first scan
opens on the rings. This reverses "List is the default view" in decision 014; the rest of 014 stands.
The switch keeps its order and keys: List `⌘1`, Treemap `⌘2`, Sunburst `⌘3`. A view chosen by hand
stays until the app quits and is not saved.

## Rationale

User ruling, 2026-12-31: the rings are what the app should show by default.

Decision 014 kept the list first because a chart alone hides names and sizes behind hover. That is
still true of the rings; the list is one key away.

## Consequences

- Benefits: the first look at a scan shows four levels of folders at once.
- Trade-offs accepted: names and sizes need a hover, and someone who prefers the list presses `⌘1`
  once per launch.
- `design/DESIGN.md` still says "List by default" until the designer updates it.
