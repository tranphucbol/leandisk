# 003: Tauri 2 with a React, TypeScript and Vite window

Status: Accepted

## Decision

leandisk is a Tauri 2 app. Scanning, the tree, volumes and deletion are Rust in `src-tauri/src`,
reached from the window only through the commands and events in `src-tauri/src/commands.rs`. The
window is React 19 and TypeScript, built by Vite and run with bun; `src/api.ts` is the one module
that calls `invoke` or `listen`, and its types mirror the Rust JSON (camelCase through serde
`rename_all`). d3-hierarchy and d3-shape are dependencies for chart layout only; React owns the DOM.

## Rationale

A disk scanner has two hard parts: walking millions of entries fast, and drawing a large hierarchy
smoothly. Rust with rayon does the first with no garbage collector and direct access to `lstat`
fields. The second is easiest in a web page, where d3's layouts and CSS transitions are already
solved. Tauri joins the two with the system WebKit, so the app ships at a few MB and starts fast.
Electron was the live alternative: one language, but a Node scanner is several times slower on a
full disk and the bundle carries its own Chromium, well over 100 MB. A native SwiftUI app was the other: best platform
fit, but no shared code with the Rust core and a smaller pool of people who can change the charts.
React over a lighter framework because the designer works in it.

## Consequences

- The tree never crosses the bridge whole. The window asks for a slice (`node_view` with a depth, a
  minimum fraction and a cap) and the Rust side folds the rest into one `rest` entry, so the window
  stays fast at millions of nodes; every new view needs a command shaped for it.
- Two toolchains: cargo for `src-tauri`, bun for the window, and a type contract between them that
  only review keeps honest. A field renamed in Rust and not in `src/api.ts` compiles on both sides.
- WebKit, not Chromium: CSS and SVG features are checked against Safari.
