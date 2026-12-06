//! Paths as people see them in messages and prompts.
//!
//! * `std::fs::canonicalize` returns verbatim paths on Windows (`\\?\E:\proj`,
//!   `\\?\UNC\srv\share`); [`canonical`] / [`simplify`] turn them back into `E:\proj` / `\\srv\share`
//!   whenever that is lossless.
//! * [`pretty`] normalises a path for display: native separators only, no duplicate or trailing
//!   separators, no leading `./` or `.\`, never an empty string.

use std::io;
use std::path::{Component, Path, PathBuf};

/// Windows `MAX_PATH`: longer paths are only reliable in their verbatim form.
const MAX_PATH: usize = 260;

/// `std::fs::canonicalize` without the Windows verbatim prefix.
pub fn canonical(path: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(path).map(simplify)
}

/// Strips the Windows verbatim prefix when the short form means exactly the same path.
/// No-op on other platforms.
pub fn simplify(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    let short = path.to_str().and_then(strip_verbatim);
    match short {
        Some(s) => PathBuf::from(s),
        None => path,
    }
}

/// Display form of a path: native separators, no `\\?\`, no `./` noise, `.` for "empty".
pub fn pretty(path: &Path) -> String {
    let cleaned: PathBuf = path.components().filter(|c| !matches!(c, Component::CurDir)).collect();
    let cleaned = simplify(cleaned);
    if cleaned.as_os_str().is_empty() { ".".to_string() } else { cleaned.to_string_lossy().into_owned() }
}

/// `\\?\C:\a` -> `C:\a`, `\\?\UNC\srv\share\a` -> `\\srv\share\a`; `None` when the path is not
/// verbatim or when the short form could be read differently by Win32 (too long, reserved device
/// names, trailing dots/spaces, wildcard characters). Pure string logic, so it is testable anywhere.
fn strip_verbatim(s: &str) -> Option<String> {
    let (short, body): (String, &str) = if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        (format!(r"\\{rest}"), rest)
    } else {
        let rest = s.strip_prefix(r"\\?\")?;
        let b = rest.as_bytes();
        let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || b[2] == b'\\');
        if !drive {
            return None;
        }
        (rest.to_string(), &rest[2..])
    };
    if short.len() >= MAX_PATH || !body.split('\\').all(component_is_plain) {
        return None;
    }
    Some(short)
}

fn component_is_plain(c: &str) -> bool {
    if c.is_empty() {
        return true;
    }
    if c.ends_with(['.', ' ']) || c.contains(['<', '>', '"', '|', '?', '*', '/', ':']) {
        return false;
    }
    let stem = c.split('.').next().unwrap_or(c).trim_end().to_ascii_uppercase();
    let numbered = (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.len() == 4
        && matches!(stem.as_bytes()[3], b'1'..=b'9');
    !(matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_drive_and_unc_prefixes() {
        assert_eq!(strip_verbatim(r"\\?\E:\concat-projects").as_deref(), Some(r"E:\concat-projects"));
        assert_eq!(
            strip_verbatim(r"\\?\E:\concat-projects\.mrgignore").as_deref(),
            Some(r"E:\concat-projects\.mrgignore")
        );
        assert_eq!(strip_verbatim(r"\\?\C:\").as_deref(), Some(r"C:\"));
        assert_eq!(strip_verbatim(r"\\?\UNC\srv\share\dir").as_deref(), Some(r"\\srv\share\dir"));
    }

    #[test]
    fn keeps_verbatim_when_the_short_form_is_not_equivalent() {
        assert_eq!(strip_verbatim(r"E:\plain"), None);
        assert_eq!(strip_verbatim(r"\\?\Volume{1234}\x"), None);
        assert_eq!(strip_verbatim(r"\\?\E:\dir\NUL"), None);
        assert_eq!(strip_verbatim(r"\\?\E:\dir\com1.txt"), None);
        assert_eq!(strip_verbatim(r"\\?\E:\dir\trailing."), None);
        assert_eq!(strip_verbatim(r"\\?\E:\dir\trailing "), None);
        let long = format!(r"\\?\E:\{}", "a".repeat(300));
        assert_eq!(strip_verbatim(&long), None);
        // dot-files and look-alikes are fine
        assert!(strip_verbatim(r"\\?\E:\.mrgignore").is_some());
        assert!(strip_verbatim(r"\\?\E:\console\com10").is_some());
    }

    #[test]
    fn pretty_drops_dot_noise() {
        assert_eq!(pretty(Path::new(".")), ".");
        assert_eq!(pretty(Path::new("")), ".");
        let sep = std::path::MAIN_SEPARATOR;
        let join = |a: &str, b: &str| format!("{a}{sep}{b}");
        assert_eq!(pretty(&Path::new(".").join(".mrgignore")), ".mrgignore");
        assert_eq!(pretty(&Path::new(".").join("mrg-x.txt")), "mrg-x.txt");
        assert_eq!(pretty(&Path::new("sub").join("out.txt")), join("sub", "out.txt"));
        assert_eq!(pretty(Path::new("sub/")), "sub");
    }

    #[cfg(windows)]
    #[test]
    fn pretty_is_native_on_windows() {
        assert_eq!(pretty(Path::new(r"E:/concat-projects//sub/")), r"E:\concat-projects\sub");
        assert_eq!(pretty(Path::new(r"\\?\E:\concat-projects")), r"E:\concat-projects");
        assert_eq!(pretty(Path::new(r".\.mrgignore")), ".mrgignore");
    }
}
