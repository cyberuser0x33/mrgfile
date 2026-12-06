//! Small, dependency-light helpers.

pub mod clock;
pub mod fmt;
pub mod path;
pub mod size;
pub mod timer;

use std::path::Path;

/// Display form of a path: forward slashes, no leading `./`.
pub fn display_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    let s = s.strip_prefix("./").or_else(|| s.strip_prefix(".\\")).unwrap_or(&s);
    if cfg!(windows) { s.replace('\\', "/") } else { s.to_string() }
}

/// Lowercased file extension without the dot (`""` when absent).
pub fn extension(rel: &str) -> &str {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    match name.rfind('.') {
        Some(0) | None => "",
        Some(i) => &name[i + 1..],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ext() {
        assert_eq!(extension("src/main.rs"), "rs");
        assert_eq!(extension("Makefile"), "");
        assert_eq!(extension(".gitignore"), "");
        assert_eq!(extension("a/b.tar.gz"), "gz");
        assert_eq!(extension("dir.d/file"), "");
    }
}
