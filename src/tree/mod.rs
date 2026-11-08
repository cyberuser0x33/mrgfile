//! Project tree rendering.
//!
//! * `compact` (default): one directory per line, no pseudo-graphics, no indentation:
//!   `src/cli/: args.rs help.rs`. Lossless, cheap in tokens, trivially parseable.
//! * `pretty`: the classic `├── │ └──` view from 0.1.x (kept as an option).

pub mod parse;
pub mod render_compact;
pub mod render_pretty;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Directory (needed only to represent *empty* directories; implied otherwise).
    Dir,
    /// File whose content is merged.
    File,
    /// File that exists but is not merged (ignored / binary / too large).
    Skipped,
    /// Ignored directory that was not traversed (tree-scope `all`).
    IgnoredDir,
}

#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
    pub path: &'a str,
    pub kind: Kind,
    /// File count for `IgnoredDir` (only with `--count-ignored`).
    pub count: Option<u32>,
}

impl<'a> Item<'a> {
    pub fn new(path: &'a str, kind: Kind) -> Self {
        Self { path, kind, count: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Compact,
    Pretty,
    None,
}

impl Style {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Pretty => "pretty",
            Self::None => "none",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "compact" => Some(Self::Compact),
            "pretty" => Some(Self::Pretty),
            "none" => Some(Self::None),
            _ => Option::None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RenderOpts {
    pub style: Style,
    /// Maximum directory depth (root files = depth 0). `None` = unlimited.
    pub depth: Option<usize>,
}

impl Default for RenderOpts {
    fn default() -> Self {
        Self { style: Style::Compact, depth: None }
    }
}

/// Renders `items` into `out`. `project` is used only by the pretty style (root line).
pub fn render(items: &[Item<'_>], project: &str, opts: RenderOpts, out: &mut String) {
    match opts.style {
        Style::Compact => render_compact::render(items, opts.depth, out),
        Style::Pretty => render_pretty::render(items, project, opts.depth, out),
        Style::None => {}
    }
}

/// Number of directory components in a directory path (`""` = 0, `"a/b"` = 2).
pub(crate) fn dir_depth(dir: &str) -> usize {
    if dir.is_empty() { 0 } else { dir.bytes().filter(|&b| b == b'/').count() + 1 }
}

/// First `n` components of a directory path.
pub(crate) fn ancestor(dir: &str, n: usize) -> &str {
    if n == 0 {
        return "";
    }
    let mut seen = 0;
    for (i, b) in dir.bytes().enumerate() {
        if b == b'/' {
            seen += 1;
            if seen == n {
                return &dir[..i];
            }
        }
    }
    dir
}

pub(crate) fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(dir_depth(""), 0);
        assert_eq!(dir_depth("a"), 1);
        assert_eq!(dir_depth("a/b/c"), 3);
        assert_eq!(ancestor("a/b/c", 0), "");
        assert_eq!(ancestor("a/b/c", 1), "a");
        assert_eq!(ancestor("a/b/c", 2), "a/b");
        assert_eq!(ancestor("a/b/c", 5), "a/b/c");
        assert_eq!(split_path("a/b/c.rs"), ("a/b", "c.rs"));
        assert_eq!(split_path("c.rs"), ("", "c.rs"));
    }
}
