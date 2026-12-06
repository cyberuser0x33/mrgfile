//! `mrg merge` / `mrg update` / (via `clone`) the merge pipeline.
//!
//! Pipeline (one pass over every file, bounded memory):
//!
//! ```text
//! scan (parallel walk) -> select (include/exclude, binary probe, size policy)
//!   -> tree -> [header placeholder] -> chunks of files:
//!        rayon: read once -> classify -> process -> render block -> count tokens
//!        ordered: write block (hash on the fly), recycle the block buffer
//!   -> patch hash -> persist atomically | split by byte ranges
//! ```

use super::{Ctx, update_gitignore};
use crate::cli::args::{FormatArg, LargeFilesArg, MergeArgs, ModeArg, TreeArg, TreeScopeArg};
use crate::config::{presets, settings};
use crate::error::{IoContext, MrgError, Result};
use crate::output::format::{self, Format};
use crate::output::header::{Header, PLACEHOLDER};
use crate::output::split::{self, BlockRef};
use crate::output::writer::PartWriter;
use crate::process::{self, Mode, scope::SkeletonScope};
use crate::scan::binary::{self, BinaryReason, Classified};
use crate::scan::filter::{self, RuleOptions};
use crate::scan::patterns::PatternSet;
use crate::scan::secrets;
use crate::scan::walker::{self, FoundKind, ScanResult, WalkConfig, WalkMode};
use crate::scan::{Diagnostics, SkipReason};
use crate::tokens::{
    self,
    counter::{CounterSet, Counts},
    registry::Registry,
};
use crate::tree::{self, Item, Kind, RenderOpts, Style};
use crate::ui::{self as ui_mod, color::Stream, pager, progress, prompt::LargeChoice};
use crate::util::{
    self, clock,
    fmt::thousands,
    size::{format_size, parse_token_limit},
    timer::{Stopwatch, format_duration},
};
use rayon::prelude::*;
use std::cell::RefCell;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SourceInfo {
    /// Credentials already removed.
    pub url: String,
    pub rev: Option<String>,
    pub commit: Option<String>,
}

pub struct MergeRequest<'a> {
    pub root: PathBuf,
    pub project: Option<String>,
    pub source: Option<SourceInfo>,
    pub args: &'a MergeArgs,
    /// `mrg update`: overwrite without asking.
    pub is_update: bool,
    /// Temporary directory (clone): never create files inside it.
    pub ephemeral_root: bool,
    /// Where the output goes when `-o` is not given.
    pub out_dir: Option<PathBuf>,
}

pub struct MergeReport {
    pub outputs: Vec<PathBuf>,
    pub elapsed: Duration,
}

struct Cand {
    rel: Box<str>,
    size: u64,
}

enum Dest {
    Stdout,
    File(PathBuf),
}

#[derive(Default)]
struct BufPool(Mutex<Vec<String>>);

impl BufPool {
    fn take(&self) -> String {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).pop().unwrap_or_default()
    }

    fn give(&self, mut s: String) {
        s.clear();
        if s.capacity() <= 4 << 20 {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).push(s);
        }
    }
}

thread_local! {
    static READ_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static PATH_BUF: RefCell<PathBuf> = RefCell::new(PathBuf::new());
}

enum Note {
    Unreadable(String),
    NotText(BinaryReason),
    Secret(&'static str),
}

struct Processed {
    block: String,
    tokens: Counts,
    words: usize,
    chars: usize,
    note: Option<Note>,
}

struct Env<'a> {
    root: &'a Path,
    fmt: Format,
    mode: Mode,
    scope: &'a SkeletonScope,
    counters: &'a CounterSet,
    pool: &'a BufPool,
    secret_scan: bool,
}

fn process_one(env: &Env<'_>, f: &Cand) -> Processed {
    let mut block = env.pool.take();
    let mut note = None;
    READ_BUF.with(|rb| {
        PATH_BUF.with(|pb| {
            let mut buf = rb.borrow_mut();
            let mut path = pb.borrow_mut();
            path.clear();
            path.push(env.root);
            path.push(&*f.rel);
            buf.clear();
            let read = File::open(&*path).and_then(|mut fh| {
                buf.reserve(f.size as usize + 1);
                fh.read_to_end(&mut buf)
            });
            match read {
                Err(e) => {
                    format::write_block(env.fmt, &f.rel, &format!("[unreadable: {e}]"), &mut block);
                    note = Some(Note::Unreadable(e.to_string()));
                }
                Ok(_) => match binary::classify(&buf) {
                    Classified::Binary(reason) => {
                        format::write_block(env.fmt, &f.rel, "[skipped: content is not valid text]", &mut block);
                        note = Some(Note::NotText(reason));
                    }
                    Classified::Text(text) => {
                        if env.secret_scan
                            && let Some(label) = secrets::find_secret(text)
                        {
                            note = Some(Note::Secret(label));
                        }
                        let mode = if env.mode == Mode::Skeleton && !env.scope.matches(&f.rel) {
                            Mode::Full
                        } else {
                            env.mode
                        };
                        let processed = process::apply(mode, util::extension(&f.rel), text);
                        format::write_block(env.fmt, &f.rel, &processed, &mut block);
                    }
                },
            }
        });
    });
    let tokens = env.counters.count_all(&block);
    let words = block.split_whitespace().count();
    let chars = if block.is_ascii() { block.len() } else { block.chars().count() };
    Processed { block, tokens, words, chars, note }
}

/// `.mrgignore` / `.gitignore` at any depth.
fn is_ignore_control_file(rel: &str) -> bool {
    matches!(rel.rsplit('/').next(), Some(".mrgignore" | ".gitignore"))
}

fn resolve_dest(output: &Option<PathBuf>, project: &str, out_dir: Option<&Path>) -> Dest {
    let default_name = format!("mrg-{project}.txt");
    match output {
        Some(p) if p.as_os_str() == "-" => Dest::Stdout,
        Some(p) if p.is_dir() || p.to_string_lossy().ends_with(['/', '\\']) => Dest::File(p.join(default_name)),
        Some(p) => Dest::File(p.clone()),
        None => Dest::File(out_dir.unwrap_or_else(|| Path::new(".")).join(default_name)),
    }
}

fn parent_dir(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn tree_style(a: TreeArg) -> Style {
    match a {
        TreeArg::Compact => Style::Compact,
        TreeArg::Pretty => Style::Pretty,
        TreeArg::None => Style::None,
    }
}

fn to_format(a: FormatArg) -> Format {
    match a {
        FormatArg::Md => Format::Md,
        FormatArg::Xml => Format::Xml,
        FormatArg::Plain => Format::Plain,
    }
}

fn build_tree_items<'a>(
    files: &'a [Cand],
    full: Option<&'a ScanResult>,
    root: &Path,
    count_ignored: bool,
) -> Vec<Item<'a>> {
    let Some(full) = full else {
        return files.iter().map(|f| Item::new(&f.rel, Kind::File)).collect();
    };
    let mut items = Vec::with_capacity(full.items.len());
    let mut cursor = 0;
    for f in &full.items {
        match f.kind {
            FoundKind::Dir => items.push(Item::new(&f.rel, Kind::Dir)),
            FoundKind::IgnoredDir => {
                let count = count_ignored.then(|| walker::count_files(&root.join(&*f.rel)));
                items.push(Item { path: &f.rel, kind: Kind::IgnoredDir, count });
            }
            FoundKind::File => {
                while cursor < files.len() && files[cursor].rel.as_bytes() < f.rel.as_bytes() {
                    cursor += 1;
                }
                let merged = files.get(cursor).is_some_and(|c| c.rel == f.rel);
                items.push(Item::new(&f.rel, if merged { Kind::File } else { Kind::Skipped }));
            }
        }
    }
    items
}

pub fn run(req: MergeRequest<'_>, ctx: &mut Ctx) -> Result<MergeReport> {
    let a = req.args;
    let mut sw = Stopwatch::start();

    let root = util::path::canonical(&req.root).at(&req.root)?;
    if !root.is_dir() {
        return Err(MrgError::usage(format!("{} is not a directory", util::path::pretty(&req.root))));
    }
    let project = req
        .project
        .clone()
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "project".to_string());

    // ---- output destination (checked early: no wasted work if the user declines)
    let dest = resolve_dest(&a.output, &project, req.out_dir.as_deref());
    let mut ui = ctx.ui;
    ui.status_to_stderr = matches!(dest, Dest::Stdout);
    let out_dir = match &dest {
        Dest::File(p) => parent_dir(p),
        Dest::Stdout => req.out_dir.clone().unwrap_or_else(|| PathBuf::from(".")),
    };
    let tmp_dir = match &dest {
        Dest::File(_) => {
            std::fs::create_dir_all(&out_dir).at(&out_dir)?;
            out_dir.clone()
        }
        Dest::Stdout => std::env::temp_dir(),
    };
    if let Dest::File(p) = &dest
        && p.exists()
        && !req.is_update
        && !ctx.yes
    {
        let question = format!("{} exists. Overwrite?", ui_mod::path_on(Stream::Err, p));
        let ok = sw.paused(|| ctx.prompter.confirm(&question, false))?;
        if !ok {
            return Err(MrgError::Other(format!("{} exists; use --yes, `mrg update` or -o", util::path::pretty(p))));
        }
    }

    // ---- .mrgignore
    let rule_opts = RuleOptions { use_mrgignore: !a.no_mrgignore, use_gitignore: !a.no_gitignore };
    let detected = presets::detect(&root);
    let mut fallback: Option<String> = None;
    if rule_opts.use_mrgignore && !filter::has_project_mrgignore(&root) {
        let text = presets::compose(&detected);
        let create = if req.ephemeral_root || !ctx.interactive() && !ctx.yes {
            false
        } else if ctx.yes {
            true
        } else {
            sw.paused(|| {
                ctx.prompter.confirm(
                    &format!(
                        "No .mrgignore in {}. Create one from the default template?",
                        ui_mod::path_on(Stream::Err, &root)
                    ),
                    true,
                )
            })?
        };
        if create {
            let p = root.join(settings::IGNORE_FILE);
            std::fs::write(&p, &text).at(&p)?;
            ui.info(&format!("[+] Created {}", ui.path(&p)));
        } else {
            ui.verbose("no .mrgignore: using built-in defaults (nothing written)");
            fallback = Some(text);
        }
    }

    // ---- processing mode
    let mode = match a.mode {
        ModeArg::Full => Mode::Full,
        ModeArg::Minify => Mode::Minify,
        ModeArg::Skeleton => Mode::Skeleton,
        ModeArg::Ask => {
            if ctx.interactive() {
                let items = [
                    "Full code".to_string(),
                    "Minify (no comments)".to_string(),
                    "Skeleton (signatures only)".to_string(),
                ];
                match sw.paused(|| ctx.prompter.select("Processing mode", &items, 0))? {
                    1 => Mode::Minify,
                    2 => Mode::Skeleton,
                    _ => Mode::Full,
                }
            } else {
                Mode::Full
            }
        }
    };

    if !a.no_update_gitignore && !req.ephemeral_root && update_gitignore(&root)? {
        ui.info("[+] Updated .gitignore");
    }

    // ---- scan
    let rules = filter::build_rules(&root, rule_opts, fallback.as_deref());
    for s in &rules.sources {
        ui.debug(&format!("rules: {s:?}"));
    }
    let include = PatternSet::new(&a.include);
    let exclude = PatternSet::new(&a.exclude);
    let bypass_rules = !include.is_empty();
    let walk_cfg = WalkConfig {
        root: root.clone(),
        include_hidden: !a.no_hidden,
        mode: WalkMode::Included {
            rules: (!bypass_rules).then(|| rules.matcher.clone()),
            use_gitignore: !bypass_rules && rule_opts.use_gitignore,
            nested_mrgignore: !bypass_rules && rule_opts.use_mrgignore,
        },
    };
    let scan = walker::walk(&walk_cfg);
    sw.lap("scan");

    // never merge our own output
    let mut own_outputs: Vec<String> = Vec::new();
    if let Dest::File(p) = &dest
        && let (Ok(dir), Some(name)) = (util::path::canonical(&out_dir), p.file_name())
    {
        if let Ok(rel) = dir.join(name).strip_prefix(&root)
            && let Some(s) = rel.to_str()
        {
            own_outputs.push(s.replace('\\', "/"));
        }
        if let Ok(rel) = dir.join(format!("mrg-{project}")).strip_prefix(&root)
            && let Some(s) = rel.to_str()
        {
            own_outputs.push(format!("{}/", s.replace('\\', "/")));
        }
    }

    // ---- select
    let mut diag = Diagnostics::new(ctx.ui.debug);
    diag.counts[SkipReason::NonUtf8Name.index()] = scan.non_utf8;
    let mut cands: Vec<Cand> = Vec::with_capacity(scan.items.len());
    for f in scan.items {
        if f.kind != FoundKind::File {
            continue;
        }
        if own_outputs.iter().any(|o| &*f.rel == o.as_str() || (o.ends_with('/') && f.rel.starts_with(o.as_str()))) {
            continue;
        }
        // Ignore-control files are never content, whatever the rules say (only an explicit
        // `--include` can bring them back).
        if include.is_empty() && is_ignore_control_file(&f.rel) {
            continue;
        }
        if !include.is_empty() && !include.matches(&f.rel) {
            diag.skip(SkipReason::NotIncluded, &f.rel, || "no --include match".into());
            continue;
        }
        if exclude.matches(&f.rel) {
            diag.skip(SkipReason::Excluded, &f.rel, || "--exclude".into());
            continue;
        }
        cands.push(Cand { rel: f.rel, size: f.size });
    }

    // binary detection (extension table, then an 8 KiB probe only for unknown extensions)
    let verdicts: Vec<Option<BinaryReason>> = cands
        .par_iter()
        .map(|c| {
            let ext = util::extension(&c.rel);
            if binary::is_known_binary_ext(ext) {
                return Some(BinaryReason::Extension);
            }
            if c.size == 0 || binary::is_known_text_ext(ext) {
                return None;
            }
            PATH_BUF.with(|pb| {
                let mut p = pb.borrow_mut();
                p.clear();
                p.push(&root);
                p.push(&*c.rel);
                binary::probe_path(&p).ok().flatten()
            })
        })
        .collect();
    let mut text_cands = Vec::with_capacity(cands.len());
    for (c, v) in cands.into_iter().zip(verdicts) {
        match v {
            Some(reason) => diag.skip(SkipReason::Binary, &c.rel, || reason.to_string()),
            None => text_cands.push(c),
        }
    }

    // size policy
    let limit = a.max_file_size.unwrap_or(settings::DEFAULT_MAX_FILE_SIZE);
    let policy = a.large_files.unwrap_or(if ctx.interactive() { LargeFilesArg::Ask } else { LargeFilesArg::Skip });
    let mut files: Vec<Cand> = Vec::with_capacity(text_cands.len());
    for c in text_cands {
        if c.size <= limit {
            files.push(c);
            continue;
        }
        let choice = match policy {
            LargeFilesArg::Include => LargeChoice::Include,
            LargeFilesArg::Skip => LargeChoice::Skip,
            LargeFilesArg::Ask => loop {
                let ch = sw.paused(|| ctx.prompter.large_file(&c.rel, &format_size(c.size), &format_size(limit)))?;
                if ch == LargeChoice::Overview {
                    let text = std::fs::read_to_string(root.join(&*c.rel)).unwrap_or_default();
                    sw.paused(|| pager::view(&c.rel, util::extension(&c.rel), &text))?;
                    continue;
                }
                break ch;
            },
        };
        match choice {
            LargeChoice::Include => files.push(c),
            _ => diag.skip(SkipReason::Size, &c.rel, || format!("{} > {}", format_size(c.size), format_size(limit))),
        }
    }
    sw.lap("select");

    if files.is_empty() {
        return Err(MrgError::Other("nothing to merge: no text files left after filtering".into()));
    }

    // ---- tree
    let style = tree_style(a.tree);
    let full_scan = if a.tree_scope == TreeScopeArg::All && style != Style::None {
        let all_rules = filter::build_rules(&root, rule_opts, fallback.as_deref());
        Some(walker::walk(&WalkConfig {
            root: root.clone(),
            include_hidden: !a.no_hidden,
            mode: WalkMode::Full { rules: all_rules.matcher },
        }))
    } else {
        None
    };
    let mut tree_text = String::new();
    {
        let items = build_tree_items(&files, full_scan.as_ref(), &root, a.count_ignored);
        tree::render(&items, &project, RenderOpts { style, depth: a.tree_depth }, &mut tree_text);
    }
    let mut section = String::new();
    if style != Style::None {
        format::write_tree_section(style.as_str(), &tree_text, None, &mut section);
    }
    sw.lap("tree");

    // ---- tokenizers (download is excluded from the timer)
    let registry = Registry::load();
    let entries = registry.resolve(&a.tokenizers)?;
    sw.paused(|| {
        let mut say = |m: &str| ui.info(m);
        tokens::prefetch(&entries, ctx.offline, &mut say)
    })?;
    let counters = tokens::load(&entries)?;
    sw.lap("tokenizers");

    // ---- header + writer
    let stamps = clock::now();
    let fmt = to_format(a.format);
    let source_line = req.source.as_ref().map(|s| {
        let mut l = s.url.clone();
        l.push_str(" @ ");
        l.push_str(s.rev.as_deref().unwrap_or("HEAD"));
        if let Some(c) = &s.commit {
            l.push_str(&format!(" ({})", &c[..c.len().min(7)]));
        }
        l
    });
    let version = crate::VERSION;
    let make_header = |files: usize, part: Option<(usize, usize)>| {
        Header {
            version,
            project: &project,
            created_utc: &stamps.utc,
            created_local: &stamps.local,
            source: source_line.as_deref(),
            part,
            mode: mode.as_str(),
            files,
        }
        .render(PLACEHOLDER)
    };
    let mut writer = PartWriter::create(&tmp_dir, make_header(files.len(), None)).at(&tmp_dir)?;
    writer.write_body(section.as_bytes())?;
    let section_tokens = counters.count_all(&section);

    // ---- the single pass over the files
    let scope = SkeletonScope::parse(&a.skeleton_scope);
    let pool = BufPool::default();
    let env =
        Env { root: &root, fmt, mode, scope: &scope, counters: &counters, pool: &pool, secret_scan: !a.no_secret_scan };
    let n_counters = counters.len();
    let mut totals = vec![0usize; n_counters];
    let (mut words, mut chars) = (section.split_whitespace().count(), section.chars().count());
    let mut blocks: Vec<BlockRef> = Vec::with_capacity(files.len());
    let mut block_tokens: Vec<Counts> = Vec::with_capacity(files.len());
    let mut warnings: Vec<String> = Vec::new();
    let pb = progress::bar(files.len() as u64, "merging", ui.quiet);
    let chunk = (rayon::current_num_threads() * 4).max(8);
    for group in files.chunks(chunk) {
        let results: Vec<Processed> = group.par_iter().map(|f| process_one(&env, f)).collect();
        for (f, r) in group.iter().zip(results) {
            let offset = writer.body_len();
            writer.write_body(r.block.as_bytes())?;
            blocks.push(BlockRef { offset, len: r.block.len() as u64 });
            for (t, v) in totals.iter_mut().zip(r.tokens.iter()) {
                *t += v;
            }
            words += r.words;
            chars += r.chars;
            match &r.note {
                Some(Note::Unreadable(e)) => warnings.push(format!("unreadable: {} ({e})", f.rel)),
                Some(Note::NotText(reason)) => {
                    diag.skip(SkipReason::Binary, &f.rel, || reason.to_string());
                }
                Some(Note::Secret(label)) => warnings.push(format!("possible secret in {}: {label}", f.rel)),
                None => {}
            }
            block_tokens.push(r.tokens);
            pool.give(r.block);
        }
        pb.inc(group.len() as u64);
    }
    pb.finish_and_clear();
    sw.lap("merge");

    let fin = writer.finish().at(&tmp_dir)?;
    let hash_hex = fin.hash_hex.clone();
    let header_tokens = counters.count_all(&fin.header);
    for (c, t) in totals.iter_mut().enumerate() {
        *t += header_tokens[c] + section_tokens[c];
    }
    words += fin.header.split_whitespace().count();
    chars += fin.header.chars().count();

    // ---- split decision
    let token_limit = parse_token_limit(a.split.as_deref().unwrap_or(settings::DEFAULT_SPLIT_TOKENS))
        .map_err(|e| MrgError::usage(e.to_string()))?;
    let heaviest = totals.iter().copied().max().unwrap_or(0);
    let can_split = matches!(dest, Dest::File(_)) && !a.no_split && !blocks.is_empty();
    let split_now = if !can_split {
        false
    } else if a.split.is_some() {
        heaviest > token_limit
    } else if heaviest > token_limit {
        if ctx.yes {
            true
        } else if ctx.interactive() {
            sw.paused(|| {
                ctx.prompter.confirm(
                    &format!("{} tokens exceed {}. Split into parts?", thousands(heaviest), thousands(token_limit)),
                    true,
                )
            })?
        } else {
            ui.warn(&format!(
                "{} tokens exceed {}; pass --split to split",
                thousands(heaviest),
                thousands(token_limit)
            ));
            false
        }
    } else {
        false
    };

    let mut outputs: Vec<PathBuf> = Vec::new();
    let size_desc;
    if split_now {
        let overhead: Vec<usize> = (0..n_counters).map(|c| header_tokens[c] + section_tokens[c]).collect();
        let plan = split::plan(blocks.len(), n_counters, |i, c| block_tokens[i][c], token_limit, &overhead);
        let parts_dir = out_dir.join(format!("mrg-{project}"));
        let total_parts = plan.len();
        let mut src = fin.file.reopen().at(&tmp_dir)?;
        let written = split::write_parts(
            &mut src,
            fin.body_start,
            &blocks,
            &plan,
            &parts_dir,
            |p| format!("mrg-{project}-part{p}.txt"),
            |p, n| make_header(plan[p - 1].len(), Some((p, n))),
            |p, range| {
                if style == Style::None {
                    return String::new();
                }
                if p == 1 {
                    return section.clone();
                }
                let items: Vec<Item<'_>> = files[range.clone()].iter().map(|f| Item::new(&f.rel, Kind::File)).collect();
                let mut t = String::new();
                tree::render(&items, &project, RenderOpts { style, depth: None }, &mut t);
                let mut s = String::new();
                format::write_tree_section(
                    style.as_str(),
                    &t,
                    Some("(only the files of this part; the full tree is in part 1)"),
                    &mut s,
                );
                s
            },
        )
        .at(&parts_dir)?;
        drop(fin);
        size_desc = format!("{total_parts} parts in {}", ui.path(&parts_dir));
        outputs.extend(written.into_iter().map(|w| w.path));
    } else {
        match &dest {
            Dest::File(p) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fin.file.as_file().set_permissions(std::fs::Permissions::from_mode(0o644));
                }
                let size = fin.body_start + fin.body_len + crate::output::header::DELIM.len() as u64;
                fin.file.persist(p).map_err(|e| MrgError::io(p, e.error))?;
                size_desc = format!("{} ({})", ui.path(p), format_size(size));
                outputs.push(p.clone());
            }
            Dest::Stdout => {
                let mut src = fin.file.reopen()?;
                std::io::copy(&mut src, &mut std::io::stdout().lock())?;
                size_desc = "stdout".to_string();
            }
        }
    }
    sw.lap("finalize");

    // ---- report
    if ui.debug {
        for l in &diag.lines {
            eprintln!("[debug] {l}");
        }
    }
    ui.print_phases(&sw);
    ui.info(&format!("[+] Created {size_desc}"));
    for w in &warnings {
        ui.warn(w);
    }
    let skipped: Vec<String> = SkipReason::ALL
        .iter()
        .filter(|r| diag.count(**r) > 0)
        .map(|r| format!("{} {}", r.label(), diag.count(*r)))
        .collect();
    ui.info(&format!(
        "Files merged: {}{}",
        thousands(files.len()),
        if skipped.is_empty() { String::new() } else { format!("  (skipped: {})", skipped.join(", ")) }
    ));
    ui.info(&format!("Words: {} | Characters: {}", thousands(words), thousands(chars)));
    if !split_now {
        ui.info(&format!("SHA3-256 (body): {hash_hex}"));
    }
    ui.info("Token statistics (approximate, header and tree included):");
    for (label, t) in counters.labels().iter().zip(&totals) {
        ui.info(&format!("  {label}: ~{}", thousands(*t)));
    }
    let elapsed = sw.elapsed();
    ui.exec_time(&format!("Execution-Time: {}", format_duration(elapsed)));
    Ok(MergeReport { outputs, elapsed })
}
