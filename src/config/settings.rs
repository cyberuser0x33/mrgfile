//! Defaults and well-known locations.

use std::path::PathBuf;

/// Files larger than this are "large" (`--max-file-size`).
pub const DEFAULT_MAX_FILE_SIZE: u64 = 100 * 1024;
/// Default token budget per part for `--split` without a value.
pub const DEFAULT_SPLIT_TOKENS: &str = "500K";
/// Name of the per-directory ignore file.
pub const IGNORE_FILE: &str = ".mrgignore";

/// `~/.config/mrgfile/ignore` (applies to every project, lowest priority).
pub fn global_ignore_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("mrgfile").join("ignore"))
}

/// Root of the tokenizer cache (`~/.local/share/mrgfile/AItokenizers` on Linux; same folder as 0.1.x).
pub fn tokenizer_cache_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("mrgfile").join("AItokenizers"))
}

/// Optional user manifest that overrides the embedded one.
pub fn user_manifest_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("mrgfile").join("manifest.json"))
}
