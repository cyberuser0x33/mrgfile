//! Ignore-rule loading. Everything is resolved relative to the *target directory*
//! (0.1.x used the current working directory, which was a bug for `mrg combine /other/path`).

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::settings;

/// Where the rules came from (shown by `--debug`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSource {
    ProjectMrgignore(PathBuf),
    GlobalMrgignore(PathBuf),
    ProjectGitignore(PathBuf),
    BuiltInDefaults,
}

#[derive(Clone)]
pub struct IgnoreRules {
    pub matcher: Arc<Gitignore>,
    pub sources: Vec<RuleSource>,
}

#[derive(Debug, Clone, Copy)]
pub struct RuleOptions {
    pub use_mrgignore: bool,
    pub use_gitignore: bool,
}

/// Builds one matcher from (in increasing priority):
/// global `~/.config/mrgfile/ignore`, `<root>/.gitignore`, `<root>/.mrgignore`.
///
/// When `<root>/.mrgignore` is missing and `fallback` is given, the fallback text
/// (the built-in base template) is used *in memory* - nothing is written to disk.
pub fn build_rules(root: &Path, opts: RuleOptions, fallback: Option<&str>) -> IgnoreRules {
    let mut builder = GitignoreBuilder::new(root);
    let mut sources = Vec::new();

    if opts.use_mrgignore {
        if let Some(global) = settings::global_ignore_path() {
            if global.is_file() && builder.add(&global).is_none() {
                sources.push(RuleSource::GlobalMrgignore(global));
            }
        }
    }
    if opts.use_gitignore {
        let gi = root.join(".gitignore");
        if gi.is_file() && builder.add(&gi).is_none() {
            sources.push(RuleSource::ProjectGitignore(gi));
        }
    }
    if opts.use_mrgignore {
        let mi = root.join(".mrgignore");
        if mi.is_file() {
            if builder.add(&mi).is_none() {
                sources.push(RuleSource::ProjectMrgignore(mi));
            }
        } else if let Some(text) = fallback {
            for line in text.lines() {
                let _ = builder.add_line(None, line);
            }
            sources.push(RuleSource::BuiltInDefaults);
        }
    }

    let matcher = builder.build().unwrap_or_else(|_| Gitignore::empty());
    IgnoreRules { matcher: Arc::new(matcher), sources }
}

/// Does `<root>/.mrgignore` exist?
pub fn has_project_mrgignore(root: &Path) -> bool {
    root.join(".mrgignore").is_file()
}
