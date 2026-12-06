//! Use-case layer: one module per subcommand. No clap types leak below this layer
//! except the argument structs, and no function here calls `process::exit`.

pub mod clone;
pub mod icons;
pub mod init;
pub mod merge;
pub mod show;
pub mod tokenizers;
pub mod tokens;
pub mod tree;
pub mod verify;

use crate::error::{IoContext, MrgError, Result};
use crate::output::{
    format::Format,
    header::{self, Located},
};
use crate::ui::{Ui, prompt::Prompter};
use std::path::{Path, PathBuf};

/// Everything a command needs from the outside world.
pub struct Ctx {
    pub ui: Ui,
    pub prompter: Box<dyn Prompter>,
    pub yes: bool,
    pub offline: bool,
}

impl Ctx {
    pub fn interactive(&self) -> bool {
        self.prompter.interactive()
    }
}

/// `mrg-*.txt` files in `dir`, newest first.
pub fn find_documents(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with("mrg-") && n.ends_with(".txt") && e.path().is_file()
        })
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

/// Explicit file, or the newest/selected `mrg-*.txt` of the current directory.
pub fn pick_document(file: Option<PathBuf>, ctx: &mut Ctx) -> Result<PathBuf> {
    if let Some(f) = file {
        return Ok(f);
    }
    let docs = find_documents(Path::new("."));
    match docs.len() {
        0 => Err(MrgError::usage("no mrg-*.txt file in the current directory; pass a file")),
        1 => Ok(docs.into_iter().next().unwrap_or_default()),
        _ if ctx.interactive() => {
            let names: Vec<String> = docs.iter().map(|p| crate::util::path::pretty(p)).collect();
            let i = ctx.prompter.select("Select a merged file", &names, 0)?;
            Ok(docs.into_iter().nth(i).unwrap_or_default())
        }
        _ => Ok(docs.into_iter().next().unwrap_or_default()),
    }
}

/// Directory chosen interactively among `.` and the visible sub-directories; `.` without a TTY.
pub fn pick_directory(ctx: &mut Ctx) -> Result<PathBuf> {
    if !ctx.interactive() {
        return Ok(PathBuf::from("."));
    }
    let mut dirs: Vec<String> = std::fs::read_dir(".")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect();
    dirs.sort();
    let mut items = vec![". (current directory)".to_string()];
    items.extend(dirs.iter().cloned());
    let i = ctx.prompter.select("Select a directory", &items, 0)?;
    Ok(if i == 0 { PathBuf::from(".") } else { PathBuf::from(&dirs[i - 1]) })
}

/// A merged document loaded into memory.
pub struct Document {
    pub bytes: Vec<u8>,
    pub loc: Located,
    pub header: header::Parsed,
    pub format: Format,
}

impl Document {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).at(path)?;
        let loc = header::locate(&bytes).ok_or_else(|| {
            let shown = crate::util::path::pretty(path);
            MrgError::usage(format!("{shown} is not an mrgfile document (no #=#=#=# delimiter)"))
        })?;
        let head_end = loc.body_start - header::DELIM.len();
        let head = std::str::from_utf8(&bytes[..head_end])
            .map_err(|_| MrgError::usage("document header is not valid UTF-8"))?;
        let parsed = header::parse(head);
        let body = std::str::from_utf8(&bytes[loc.body_start..loc.body_end]).unwrap_or("");
        let format = Format::detect(body);
        Ok(Self { bytes, loc, header: parsed, format })
    }

    pub fn body(&self) -> Result<&str> {
        std::str::from_utf8(&self.bytes[self.loc.body_start..self.loc.body_end])
            .map_err(|_| MrgError::usage("document body is not valid UTF-8"))
    }
}

/// Keeps mrg's own files out of git: adds `.mrgignore`, `mrg-*.txt` and `mrg-*/` to `.gitignore`.
/// Runs on every merge unless `--no-update-gitignore` is given, but only for a project that already
/// uses git (a `.gitignore` or a `.git` next to it); it never creates a `.gitignore` out of nothing.
/// Returns whether the file was changed.
pub fn update_gitignore(root: &Path) -> Result<bool> {
    const WANTED: [&str; 3] = [".mrgignore", "mrg-*.txt", "mrg-*/"];
    let path = root.join(".gitignore");
    if !path.exists() && !root.join(".git").exists() {
        return Ok(false);
    }
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let have: Vec<&str> = existing.lines().map(str::trim).collect();
    let missing: Vec<&str> = WANTED.iter().copied().filter(|w| !have.contains(w)).collect();
    if missing.is_empty() {
        return Ok(false);
    }
    let mut out = existing;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str("# mrgfile\n");
    for m in missing {
        out.push_str(m);
        out.push('\n');
    }
    std::fs::write(&path, out).at(&path)?;
    Ok(true)
}

#[cfg(test)]
mod gitignore_tests {
    use super::update_gitignore;
    use std::fs;

    #[test]
    fn adds_missing_lines_once() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join(".gitignore"), "/target\nmrg-*.txt").unwrap();
        assert!(update_gitignore(d.path()).unwrap());
        let s = fs::read_to_string(d.path().join(".gitignore")).unwrap();
        assert!(s.starts_with("/target\nmrg-*.txt\n"), "{s}");
        assert!(s.contains("# mrgfile\n.mrgignore\nmrg-*/\n"), "{s}");
        assert_eq!(s.matches("mrg-*.txt").count(), 1, "{s}");
        // second run: nothing left to add
        assert!(!update_gitignore(d.path()).unwrap());
    }

    #[test]
    fn needs_a_git_project() {
        let d = tempfile::tempdir().unwrap();
        assert!(!update_gitignore(d.path()).unwrap());
        assert!(!d.path().join(".gitignore").exists());
        fs::create_dir(d.path().join(".git")).unwrap();
        assert!(update_gitignore(d.path()).unwrap());
        assert!(d.path().join(".gitignore").is_file());
    }
}
