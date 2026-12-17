# Update check

The in-app update (decision 010) is checked locally against a `latest.json` you serve yourself,
with a throwaway signing key. Never use the real key for this, and never publish what you build
here.

## Unit tests

`cargo test update::` covers the install guards (`eligibility`), the JSON the window reads for each
phase, ask-first (a check never downloads), refusing a download or restart with nothing to act on,
the automatic switch and the timer. They use a fake source; nothing touches the network.

## A throwaway key and a newer payload

Everything goes under `$TMPDIR/leandisk-update-test/`, by its resolved path: `$TMPDIR` runs through
the `/var` symlink, and the updater refuses an app whose path holds a symlink.

```sh
W=$(cd "$TMPDIR" && pwd -P)/leandisk-update-test; mkdir -p "$W"
bunx tauri signer generate --ci -p throwaway -w "$W/test.key"
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$W/test.key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=throwaway
PUB=$(cat "$W/test.key.pub")
bun run tauri build --target universal-apple-darwin \
  --config "{\"version\":\"0.1.1\",\"bundle\":{\"createUpdaterArtifacts\":true},\"plugins\":{\"updater\":{\"pubkey\":\"$PUB\"}}}"
```

The payload is `src-tauri/target/universal-apple-darwin/release/bundle/macos/leandisk.app.tar.gz`
with its `.sig`. Check it the way the release workflow does (the third argument replaces the key
committed in `tauri.conf.json`), then write the manifest:

```sh
(cd src-tauri && cargo run --example verify_update -- \
  target/universal-apple-darwin/release/bundle/macos/leandisk.app.tar.gz 0.1.1 "$W/test.key.pub")
```

```sh
VERSION=0.1.1 TAG=v0.1.1 REPOSITORY=tranphucbol/leandisk \
  ASSET=src-tauri/target/universal-apple-darwin/release/bundle/macos/leandisk.app.tar.gz \
  scripts/latest-json.sh > "$W/latest.json"
jq . "$W/latest.json"
```

## The app that checks

A debug `.app` accepts a plain `http://` endpoint (a release build refuses one), and being a bundle
it passes the "unpackaged" guard:

```sh
bun run tauri build --debug --bundles app \
  --config "{\"plugins\":{\"updater\":{\"pubkey\":\"$PUB\"}}}"
cp -R src-tauri/target/debug/bundle/macos/leandisk.app "$W/"
```

Serve the manifest, with `url` rewritten to the local payload:

```sh
cp src-tauri/target/universal-apple-darwin/release/bundle/macos/leandisk.app.tar.gz "$W/"
jq '.platforms[].url = "http://127.0.0.1:8765/leandisk.app.tar.gz"' "$W/latest.json" > "$W/serve.json"
(cd "$W" && python3 -m http.server 8765 --bind 127.0.0.1)
```

Launch it with the override and watch its log; the first check runs 10 seconds after launch:

```sh
LEANDISK_UPDATE_ENDPOINT=http://127.0.0.1:8765/serve.json \
  "$W/leandisk.app/Contents/MacOS/leandisk" 2>&1 | grep "update check"
```

| Path      | How                                                                                      | Log line                                                        |
| --------- | ---------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| Found     | manifest version 0.1.1 against the 0.1.0 app                                             | `update check (automatic): Available { version: "0.1.1", …`     |
| No update | `jq '.version = "0.1.0"'` into the served file                                           | `Current { version: "0.1.0" }`                                  |
| Guard     | the bare binary `src-tauri/target/debug/leandisk`, or the `.app` in a `chmod 555` folder | `Unsupported { reason: Unpackaged }` / `NotWritable`            |
| Symlink   | launch through `$TMPDIR/…` instead of the resolved path                                  | `Failed { message: "This copy of leandisk can't update itself…` |
| Offline   | stop the server                                                                          | `Failed { message: "Couldn't reach GitHub…`                     |

Download and restart are pressed in the window (the title-bar chip); the plan's live test lists
those rows. A download cut off halfway (stop the server once the chip shows a percentage) answers
"The download stopped before it finished. Press Update to try again." and the chip offers the
update again. To press the chip from a script, use Accessibility (`perform action "AXPress"` on the
button named `Update 0.1.2` in System Events) rather than a mouse click, which lands on whatever
window is in front. Afterwards remove `$W` and turn the automatic switch back on if you turned it off: it is
saved in `~/Library/Application Support/com.leandisk.app/updates.json`.
