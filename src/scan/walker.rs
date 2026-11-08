//! Parallel directory walker.
//!
//! Each worker thread collects into a thread-local `Vec` and flushes it once on drop,
//! so there is no channel send / lock per directory entry.

use ignore::gitignore::Gitignore;
use ignore::{DirEntry, ParallelVisitor, ParallelVisitorBuilder, WalkBuilder, WalkState};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundKind {
    File,
    Dir,
    /// Directory matched by ignore rules; **not** traversed (tree-scope `all`).
    IgnoredDir,
}

#[derive(Debug, Clone)]
pub struct Found {
    /// Relative path with `/` separators. One allocation per entry.
    pub rel: Box<str>,
    pub size: u64,
    pub kind: FoundKind,
    /// File matched by ignore rules (only meaningful for `WalkMode::Full`).
    pub ignored: bool,
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub items: Vec<Found>,
    /// Entries whose names are not valid UTF-8 (cannot be addressed reliably; skipped).
    pub non_utf8: usize,
}

impl ScanResult {
    pub fn sort(&mut self) {
        self.items.sort_unstable_by(|a, b| a.rel.as_bytes().cmp(b.rel.as_bytes()));
    }
}

#[derive(Clone)]
pub enum WalkMode {
    /// Honour `.gitignore`/`.mrgignore`; ignored entries never appear.
    Included { rules: Option<Arc<Gitignore>>, use_gitignore: bool, nested_mrgignore: bool },
    /// No pruning except `.git`; ignored entries are *reported*, ignored dirs are not entered.
    Full { rules: Arc<Gitignore> },
}

#[derive(Clone)]
pub struct WalkConfig {
    /// Canonical root directory.
    pub root: PathBuf,
    pub include_hidden: bool,
    pub mode: WalkMode,
}

#[derive(Default)]
struct Out {
    items: Vec<Found>,
    non_utf8: usize,
}

struct Visitor {
    root: Arc<PathBuf>,
    full_rules: Option<Arc<Gitignore>>,
    local: Out,
    sink: Arc<Mutex<Out>>,
}

impl Drop for Visitor {
    fn drop(&mut self) {
        if let Ok(mut g) = self.sink.lock() {
            g.items.append(&mut self.local.items);
            g.non_utf8 += self.local.non_utf8;
        }
    }
}

fn rel_string(rel: &Path) -> Option<Box<str>> {
    let s = rel.to_str()?;
    Some(if cfg!(windows) { s.replace('\\', "/").into() } else { s.into() })
}

impl ParallelVisitor for Visitor {
    fn visit(&mut self, entry: Result<DirEntry, ignore::Error>) -> WalkState {
        let Ok(entry) = entry else { return WalkState::Continue };
        if entry.depth() == 0 {
            return WalkState::Continue;
        }
        let Ok(rel_path) = entry.path().strip_prefix(self.root.as_path()) else {
            return WalkState::Continue;
        };
        let file_type = entry.file_type();
        let is_dir = file_type.is_some_and(|t| t.is_dir());
        let is_file = file_type.is_some_and(|t| t.is_file());
        if !is_dir && !is_file {
            return WalkState::Continue; // symlinks, sockets, ...
        }
        let Some(rel) = rel_string(rel_path) else {
            self.local.non_utf8 += 1;
            return if is_dir { WalkState::Skip } else { WalkState::Continue };
        };

        let ignored = match &self.full_rules {
            Some(rules) => rules.matched(entry.path(), is_dir).is_ignore(),
            None => false,
        };

        if is_dir {
            if ignored {
                self.local.items.push(Found { rel, size: 0, kind: FoundKind::IgnoredDir, ignored });
                return WalkState::Skip;
            }
            self.local.items.push(Found { rel, size: 0, kind: FoundKind::Dir, ignored });
        } else {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            self.local.items.push(Found { rel, size, kind: FoundKind::File, ignored });
        }
        WalkState::Continue
    }
}

struct VisitorBuilder {
    root: Arc<PathBuf>,
    full_rules: Option<Arc<Gitignore>>,
    sink: Arc<Mutex<Out>>,
}

impl<'s> ParallelVisitorBuilder<'s> for VisitorBuilder {
    fn build(&mut self) -> Box<dyn ParallelVisitor + 's> {
        Box::new(Visitor {
            root: self.root.clone(),
            full_rules: self.full_rules.clone(),
            local: Out::default(),
            sink: self.sink.clone(),
        })
    }
}

/// Walks `cfg.root`; result is sorted by relative path (deterministic).
pub fn walk(cfg: &WalkConfig) -> ScanResult {
    let mut b = WalkBuilder::new(&cfg.root);
    b.hidden(!cfg.include_hidden).follow_links(false).ignore(false).git_global(false);

    let full_rules = match &cfg.mode {
        WalkMode::Included { rules, use_gitignore, nested_mrgignore } => {
            b.git_ignore(*use_gitignore)
                .git_exclude(*use_gitignore)
                // Rules are read relative to the target directory only. Looking at parent
                // directories would let a stray ~/.mrgignore or ~/.gitignore (e.g. a 0.1.x
                // template that ignores `*.png`, `bin/` and `.mrgignore`) silently drop files.
                // The target's own .gitignore/.mrgignore are applied by `rules.matcher`.
                .parents(false)
                .require_git(false);
            if *nested_mrgignore {
                b.add_custom_ignore_filename(".mrgignore");
            }
            let rules = rules.clone();
            b.filter_entry(move |e| {
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                if e.depth() == 0 {
                    return true;
                }
                if is_dir && e.file_name() == ".git" {
                    return false;
                }
                match &rules {
                    Some(g) => !g.matched(e.path(), is_dir).is_ignore(),
                    None => true,
                }
            });
            None
        }
        WalkMode::Full { rules } => {
            b.standard_filters(false).hidden(!cfg.include_hidden);
            b.filter_entry(|e| !(e.depth() > 0 && e.file_name() == ".git"));
            Some(rules.clone())
        }
    };

    let sink = Arc::new(Mutex::new(Out::default()));
    let mut vb = VisitorBuilder { root: Arc::new(cfg.root.clone()), full_rules, sink: sink.clone() };
    b.build_parallel().visit(&mut vb);
    drop(vb);

    let out = match Arc::try_unwrap(sink) {
        Ok(m) => m.into_inner().unwrap_or_default(),
        Err(arc) => std::mem::take(&mut *arc.lock().unwrap_or_else(|e| e.into_inner())),
    };
    let mut result = ScanResult { items: out.items, non_utf8: out.non_utf8 };
    result.sort();
    result
}

/// Cheap recursive file count for `--count-ignored` (no ignore rules, no symlink following).
pub fn count_files(dir: &Path) -> u32 {
    let mut n = 0u32;
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    for e in rd.flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => n = n.saturating_add(count_files(&e.path())),
            Ok(t) if t.is_file() => n = n.saturating_add(1),
            _ => {}
        }
    }
    n
}
