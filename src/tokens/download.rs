//! Lazy, atomic, verified tokenizer downloads (ureq + rustls).

use super::manifest::Entry;
use crate::config::settings;
use crate::error::{IoContext, MrgError, Result};
use crate::util::fmt::hex;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

const MAX_BYTES: u64 = 256 * 1024 * 1024;
const RETRIES: u32 = 3;

pub fn cache_dir() -> Result<PathBuf> {
    settings::tokenizer_cache_dir().ok_or_else(|| MrgError::Other("cannot determine the data directory".into()))
}

pub fn path_for(entry: &Entry) -> Result<PathBuf> {
    Ok(cache_dir()?.join(&entry.file))
}

pub fn is_cached(entry: &Entry) -> bool {
    path_for(entry).map(|p| p.is_file()).unwrap_or(false)
}

/// Makes sure the file exists locally. `offline` forbids network access.
/// `note` receives short status lines (printed by the caller, outside the timed section).
pub fn ensure(entry: &Entry, offline: bool, note: &mut dyn FnMut(&str)) -> Result<PathBuf> {
    let path = path_for(entry)?;
    if path.is_file() {
        return Ok(path);
    }
    if offline {
        return Err(MrgError::Network(format!("tokenizer '{}' is not cached and --offline is set", entry.id)));
    }
    let dir = cache_dir()?;
    std::fs::create_dir_all(&dir).at(&dir)?;
    note(&format!("downloading tokenizer {} ...", entry.display));

    let mut last = String::new();
    for attempt in 1..=RETRIES {
        match fetch(entry, &dir) {
            Ok(tmp) => {
                tmp.persist(&path).map_err(|e| MrgError::io(&path, e.error))?;
                return Ok(path);
            }
            Err(e) => {
                last = e.to_string();
                if attempt < RETRIES {
                    std::thread::sleep(Duration::from_millis(500 * u64::from(attempt)));
                }
            }
        }
    }
    Err(MrgError::Network(format!("{}: {last}", entry.url)))
}

/// Forces a fresh download (`mrg tokenizers update`).
pub fn refresh(entry: &Entry, note: &mut dyn FnMut(&str)) -> Result<PathBuf> {
    let path = path_for(entry)?;
    let _ = std::fs::remove_file(&path);
    ensure(entry, false, note)
}

fn fetch(entry: &Entry, dir: &std::path::Path) -> Result<tempfile::NamedTempFile> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("mrgfile/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent.get(&entry.url).call().map_err(|e| MrgError::Network(e.to_string()))?;
    let mut reader = resp.into_reader().take(MAX_BYTES);
    let mut tmp = tempfile::Builder::new().prefix(".tok-").tempfile_in(dir)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| MrgError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        tmp.write_all(&buf[..n])?;
    }
    tmp.flush()?;
    if let Some(expected) = &entry.sha256 {
        let actual = hex(hasher.finalize().as_slice());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(MrgError::Network(format!("sha256 mismatch (expected {expected}, got {actual})")));
        }
    }
    Ok(tmp)
}
