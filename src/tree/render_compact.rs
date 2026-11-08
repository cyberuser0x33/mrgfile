//! Compact tree: one directory per line, full relative path, space separated entries.
//!
//! ```text
//! ./: Cargo.toml README.md
//! src/: lib.rs main.rs
//! src/cli/: args.rs help.rs
//! assets/: frame_{001..240}.png
//! ```
//!
//! Directories that only contain sub-directories get no line of their own
//! (they are implied by the deeper lines), which collapses single-child chains for free.
//!
//! Markers (only used with `--tree-scope all`):
//! * `name!`          file present but not merged
//! * `dir/!` `dir/!(N)` ignored directory, not traversed (optionally with its file count)
//! * `{a..b}`         numbered range (lossless)
//! * `*.ext×N!`       N unmerged files with the same extension (lossy by design)
//! * `…(+K)`          K entries hidden by `--tree-depth`

use super::{Item, Kind, ancestor, dir_depth, split_path};
use std::fmt::Write as _;

pub const LEGEND: &str = "# legend: name! = not merged | dir/! = ignored dir, not traversed | {a..b} = numbered range | *.ext×N! = N unmerged files | …(+K) = hidden by depth\n";

const MIN_RANGE: usize = 4;
const MIN_EXT_GROUP: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Dir,
    File,
    Skipped,
    IgnoredDir,
    Hidden,
}

struct Row<'a> {
    dir: &'a str,
    name: &'a str,
    kind: RowKind,
    count: Option<u32>,
}

fn cmp_dir(a: &str, b: &str) -> std::cmp::Ordering {
    // Component-wise: "a" < "a/b" < "a-b" (descendants stay contiguous).
    a.split('/').cmp(b.split('/'))
}

fn has_descendant(dir: &str, other: &str) -> bool {
    other.len() > dir.len() && other.as_bytes()[dir.len()] == b'/' && other.starts_with(dir)
        || (dir.is_empty() && !other.is_empty())
}

pub fn needs_quote(name: &str) -> bool {
    name.is_empty()
        || name.starts_with(['#', '"', '*', '…'])
        || name.ends_with('!')
        || name.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\\' | '{' | '}' | '×'))
}

fn write_name(out: &mut String, name: &str) {
    if needs_quote(name) {
        out.push('"');
        for c in name.chars() {
            if c == '"' || c == '\\' {
                out.push('\\');
            }
            out.push(c);
        }
        out.push('"');
    } else {
        out.push_str(name);
    }
}

/// `(prefix, digits, suffix)` around the last digit run of `name`.
fn split_number(name: &str) -> Option<(&str, &str, &str)> {
    let b = name.as_bytes();
    let end = b.iter().rposition(u8::is_ascii_digit)? + 1;
    let start = b[..end].iter().rposition(|c| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    Some((&name[..start], &name[start..end], &name[end..]))
}

pub fn render(items: &[Item<'_>], depth: Option<usize>, out: &mut String) {
    let mut rows: Vec<Row<'_>> = Vec::with_capacity(items.len());
    let mut any_marker = false;

    for it in items {
        let (dir, name, kind) = match it.kind {
            Kind::Dir => (it.path, "", RowKind::Dir),
            other => {
                let (d, n) = split_path(it.path);
                let k = match other {
                    Kind::File => RowKind::File,
                    Kind::Skipped => RowKind::Skipped,
                    _ => RowKind::IgnoredDir,
                };
                (d, n, k)
            }
        };
        if matches!(kind, RowKind::Skipped | RowKind::IgnoredDir) {
            any_marker = true;
        }
        if let Some(max) = depth {
            if dir_depth(dir) > max {
                rows.push(Row { dir: ancestor(dir, max), name: "", kind: RowKind::Hidden, count: None });
                continue;
            }
        }
        rows.push(Row { dir, name, kind, count: it.count });
    }

    rows.sort_unstable_by(|a, b| cmp_dir(a.dir, b.dir).then_with(|| a.name.as_bytes().cmp(b.name.as_bytes())));

    if any_marker {
        out.push_str(LEGEND);
    }

    let mut i = 0;
    while i < rows.len() {
        let dir = rows[i].dir;
        let mut j = i;
        while j < rows.len() && rows[j].dir == dir {
            j += 1;
        }
        let group = &rows[i..j];
        let has_entries = group.iter().any(|r| r.kind != RowKind::Dir);
        if !has_entries && rows.get(j).is_some_and(|n| has_descendant(dir, n.dir)) {
            i = j;
            continue; // implied by deeper lines
        }
        if dir.is_empty() {
            out.push_str("./:");
        } else {
            out.push_str(dir);
            out.push_str("/:");
        }
        write_group(out, group);
        out.push('\n');
        i = j;
    }
}

fn write_group(out: &mut String, group: &[Row<'_>]) {
    let entries: Vec<&Row<'_>> =
        group.iter().filter(|r| matches!(r.kind, RowKind::File | RowKind::Skipped | RowKind::IgnoredDir)).collect();
    let hidden = group.iter().filter(|r| r.kind == RowKind::Hidden).count();

    // Extension groups for unmerged files (only worth it for big batches).
    let mut ext_groups: Vec<(&str, usize, bool)> = Vec::new();
    if entries.iter().filter(|r| r.kind == RowKind::Skipped).count() >= MIN_EXT_GROUP {
        for r in entries.iter().filter(|r| r.kind == RowKind::Skipped && !needs_quote(r.name)) {
            if let Some(dot) = r.name.rfind('.').filter(|&d| d > 0 && d + 1 < r.name.len()) {
                let ext = &r.name[dot..];
                match ext_groups.iter_mut().find(|g| g.0 == ext) {
                    Some(g) => g.1 += 1,
                    None => ext_groups.push((ext, 1, false)),
                }
            }
        }
    }

    let mut k = 0;
    while k < entries.len() {
        let r = entries[k];
        match r.kind {
            RowKind::IgnoredDir => {
                out.push(' ');
                write_name(out, r.name);
                out.push_str("/!");
                if let Some(c) = r.count {
                    let _ = write!(out, "({c})");
                }
                k += 1;
            }
            RowKind::Skipped | RowKind::File => {
                let marker = r.kind == RowKind::Skipped;
                // 1) ext group
                if marker && !needs_quote(r.name) {
                    if let Some(dot) = r.name.rfind('.').filter(|&d| d > 0 && d + 1 < r.name.len()) {
                        let ext = &r.name[dot..];
                        if let Some(g) = ext_groups.iter_mut().find(|g| g.0 == ext && g.1 >= MIN_EXT_GROUP) {
                            if !g.2 {
                                g.2 = true;
                                let _ = write!(out, " *{ext}×{}!", g.1);
                            }
                            k += 1;
                            continue;
                        }
                    }
                }
                // 2) numbered range
                if !needs_quote(r.name) {
                    if let Some((pre, digits, suf)) = split_number(r.name).filter(|(_, d, _)| d.len() <= 18) {
                        let first: u64 = digits.parse().unwrap_or(0);
                        let mut last = k;
                        let mut expect = first;
                        while last + 1 < entries.len() {
                            let n = entries[last + 1];
                            if n.kind != r.kind || needs_quote(n.name) {
                                break;
                            }
                            match split_number(n.name) {
                                Some((p2, d2, s2))
                                    if p2 == pre
                                        && s2 == suf
                                        && d2.len() == digits.len()
                                        && d2.parse::<u64>().ok() == expect.checked_add(1) =>
                                {
                                    expect += 1;
                                    last += 1;
                                }
                                _ => break,
                            }
                        }
                        if last + 1 - k >= MIN_RANGE {
                            let w = digits.len();
                            let _ = write!(out, " {pre}{{{first:0w$}..{expect:0w$}}}{suf}");
                            if marker {
                                out.push('!');
                            }
                            k = last + 1;
                            continue;
                        }
                    }
                }
                out.push(' ');
                write_name(out, r.name);
                if marker {
                    out.push('!');
                }
                k += 1;
            }
            _ => k += 1,
        }
    }
    if hidden > 0 {
        let _ = write!(out, " …(+{hidden})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Item, Kind};

    fn f(p: &str) -> Item<'_> {
        Item::new(p, Kind::File)
    }

    fn rendered(items: &[Item<'_>], depth: Option<usize>) -> String {
        let mut s = String::new();
        render(items, depth, &mut s);
        s
    }

    #[test]
    fn basic_layout() {
        let items = [f("src/main.rs"), f("Cargo.toml"), f("src/cli/args.rs"), f("README.md"), f("src/lib.rs")];
        assert_eq!(rendered(&items, None), "./: Cargo.toml README.md\nsrc/: lib.rs main.rs\nsrc/cli/: args.rs\n");
    }

    #[test]
    fn single_child_chains_collapse() {
        let items = [f("a/b/c/d.rs"), Item::new("a", Kind::Dir), Item::new("a/b", Kind::Dir)];
        assert_eq!(rendered(&items, None), "a/b/c/: d.rs\n");
    }

    #[test]
    fn empty_dir_is_kept() {
        let items = [f("a.rs"), Item::new("empty", Kind::Dir), Item::new("x", Kind::Dir), f("x/y.rs")];
        assert_eq!(rendered(&items, None), "./: a.rs\nempty/:\nx/: y.rs\n");
    }

    #[test]
    fn ordering_keeps_descendants_together() {
        let items = [f("a-b/z.rs"), f("a/b/y.rs"), f("a/x.rs")];
        assert_eq!(rendered(&items, None), "a/: x.rs\na/b/: y.rs\na-b/: z.rs\n");
    }

    #[test]
    fn numbered_ranges() {
        let mut v: Vec<String> = (1..=12).map(|n| format!("img/frame_{n:03}.png")).collect();
        v.push("img/logo.png".into());
        let items: Vec<Item<'_>> = v.iter().map(|p| f(p)).collect();
        assert_eq!(rendered(&items, None), "img/: frame_{001..012}.png logo.png\n");
        // below the threshold -> listed normally
        let items = [f("a1.txt"), f("a2.txt"), f("a3.txt")];
        assert_eq!(rendered(&items, None), "./: a1.txt a2.txt a3.txt\n");
    }

    #[test]
    fn markers_and_legend() {
        let items = [
            f("src/main.rs"),
            Item::new("logo.png", Kind::Skipped),
            Item { path: "node_modules", kind: Kind::IgnoredDir, count: Some(12403) },
            Item::new("target", Kind::IgnoredDir),
        ];
        let s = rendered(&items, None);
        assert!(s.starts_with("# legend:"));
        assert!(s.contains("./: logo.png! node_modules/!(12403) target/!\n"));
        assert!(s.contains("src/: main.rs\n"));
    }

    #[test]
    fn ext_group_for_unmerged() {
        let v: Vec<String> = (0..10).map(|n| format!("pics/p{}x.jpg", n * 7)).collect();
        let items: Vec<Item<'_>> = v.iter().map(|p| Item::new(p, Kind::Skipped)).collect();
        assert!(rendered(&items, None).contains("pics/: *.jpg×10!\n"));
    }

    #[test]
    fn quoting() {
        let items = [f("my file.txt"), f("a\"b.txt"), f("odd!")];
        let s = rendered(&items, None);
        assert_eq!(s, "./: \"a\\\"b.txt\" \"my file.txt\" \"odd!\"\n");
    }

    #[test]
    fn depth_limit() {
        let items = [f("top.rs"), f("a/one.rs"), f("a/b/two.rs"), f("a/b/c/three.rs")];
        assert_eq!(rendered(&items, Some(1)), "./: top.rs\na/: one.rs …(+2)\n");
        assert_eq!(rendered(&items, Some(0)), "./: top.rs …(+3)\n");
    }
}
