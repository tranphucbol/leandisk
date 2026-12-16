#!/bin/sh
# Everything a change must pass before it is done, in the order the fastest failure shows first.
# `bun run check` runs this; AGENTS.md lists the same commands one by one.
set -eu

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

step() {
  printf '\n== %s\n' "$*"
  "$@"
}

step bun run format:check
step bun run lint
step bun run build
cd src-tauri
step cargo fmt --check
step cargo clippy --all-targets -- -D warnings
step cargo test
printf '\nall checks passed\n'
