//! Checks an update payload the way installed copies will: its `.sig` must verify against the
//! public key in `tauri.conf.json` and name the version being released (decision 011).
//!
//! cargo run --example verify_update -- <leandisk.app.tar.gz> <version> [<key.pub>]
//!
//! A third argument checks against that public key instead, for a local test with a throwaway key.
//!
//! The release workflow runs it before publishing, so a release signed with a key the installs do
//! not trust fails there instead of stranding every copy.

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};

const CONFIG: &str = "tauri.conf.json";
const VERSION_FIELD: &str = "version:";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (payload, version, key) = match args.as_slice() {
        [payload, version] => (payload, version, None),
        [payload, version, key] => (payload, version, Some(Path::new(key))),
        _ => {
            eprintln!("usage: verify_update <leandisk.app.tar.gz> <version> [<key.pub>]");
            process::exit(2);
        }
    };
    match verify(Path::new(payload), version, key) {
        Ok(comment) => println!("signature ok: {comment}"),
        Err(error) => {
            eprintln!("{payload}: {error}");
            process::exit(1);
        }
    }
}

fn verify(payload: &Path, version: &str, key: Option<&Path>) -> Result<String, String> {
    let pubkey = match key {
        Some(key) => {
            String::from_utf8(read(key)?).map_err(|error| format!("{}: {error}", key.display()))?
        }
        None => committed_pubkey()?,
    };
    let public_key = PublicKey::decode(&decode(pubkey.trim())?)
        .map_err(|error| format!("public key: {error}"))?;

    let mut sig_path = payload.as_os_str().to_owned();
    sig_path.push(".sig");
    let sig_path = PathBuf::from(sig_path);
    let sig_text = String::from_utf8(read(&sig_path)?)
        .map_err(|error| format!("{}: {error}", sig_path.display()))?;
    let signature = Signature::decode(&decode(sig_text.trim())?)
        .map_err(|error| format!("{}: {error}", sig_path.display()))?;

    public_key
        .verify(&read(payload)?, &signature, false)
        .map_err(|error| format!("does not verify against the public key: {error}"))?;

    let comment = signature.trusted_comment().to_string();
    let signed = comment
        .split('\t')
        .find_map(|field| field.strip_prefix(VERSION_FIELD));
    match signed {
        Some(signed) if signed == version => Ok(comment),
        Some(signed) => Err(format!("signed for version {signed}, not {version}")),
        None => Err(format!("the signature names no version: {comment}")),
    }
}

fn committed_pubkey() -> Result<String, String> {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join(CONFIG);
    let config: serde_json::Value = serde_json::from_slice(&read(&config)?)
        .map_err(|error| format!("{}: {error}", config.display()))?;
    config["plugins"]["updater"]["pubkey"]
        .as_str()
        .filter(|key| !key.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("plugins.updater.pubkey in {CONFIG} is empty"))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn decode(base64: &str) -> Result<String, String> {
    let bytes = STANDARD
        .decode(base64)
        .map_err(|error| format!("not base64: {error}"))?;
    String::from_utf8(bytes).map_err(|error| format!("not text: {error}"))
}
