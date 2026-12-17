#!/bin/sh
# Prints the update manifest the installed copies fetch from
# https://github.com/<repo>/releases/latest/download/latest.json (decision 010).
#
# Usage: VERSION=0.2.0 TAG=v0.2.0 REPOSITORY=tranphucbol/leandisk \
#          ASSET=src-tauri/target/universal-apple-darwin/release/bundle/macos/leandisk.app.tar.gz \
#          scripts/latest-json.sh > latest.json
#
# One universal payload serves both architectures, so both platform keys point at it. The URL is
# derived from the tag, which is where `gh release create` uploads the asset.
set -eu

: "${VERSION:?VERSION is the version without the v}"
: "${TAG:?TAG is the git tag being released}"
: "${REPOSITORY:?REPOSITORY is owner/name on GitHub}"
: "${ASSET:?ASSET is the path to leandisk.app.tar.gz}"

signature_file="$ASSET.sig"
if [ ! -s "$signature_file" ]; then
  echo "latest-json: $signature_file is missing or empty; was the build given the signing key?" >&2
  exit 1
fi

url="https://github.com/$REPOSITORY/releases/download/$TAG/$(basename "$ASSET")"
jq -n \
  --arg version "$VERSION" \
  --arg notes "https://github.com/$REPOSITORY/releases/tag/$TAG" \
  --arg pub_date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg url "$url" \
  --rawfile signature "$signature_file" \
  '{
    version: $version,
    notes: $notes,
    pub_date: $pub_date,
    platforms: {
      "darwin-aarch64": { signature: ($signature | rtrimstr("\n")), url: $url },
      "darwin-x86_64": { signature: ($signature | rtrimstr("\n")), url: $url }
    }
  }'
