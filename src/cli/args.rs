//! Command-line definition (clap derive). Every flag is documented here; the flag list in
//! `mrg -h` (see `help.rs`), `docs/CLI.md` and the man page all derive from these doc comments.

use crate::util::size::{SizeParseError, parse_size};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "mrg",
    version,
    about = "Merge project files into one structured document for LLM context",
    long_about = "mrg merges a project into a single text document (header, file tree, file contents) \
                  and reports token counts for popular model families.",
    arg_required_else_help = true,
    propagate_version = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Args, Debug, Clone)]
pub struct GlobalArgs {
    /// Print extra information about what is being done.
    #[arg(short, long, global = true, help_heading = "Diagnostics")]
    pub verbose: bool,
    /// Print why every file was skipped (binary, ignored, size, ...) and per-phase timings.
    #[arg(long, global = true, help_heading = "Diagnostics")]
    pub debug: bool,
    /// Only print errors and the final result lines.
    #[arg(short, long, global = true, help_heading = "Diagnostics")]
    pub quiet: bool,
    /// Never prompt; use defaults (safe for CI and pipes). Detected automatically without a TTY.
    #[arg(long, global = true, help_heading = "Interaction")]
    pub non_interactive: bool,
    /// Answer "yes" to confirmations (overwrite, create .mrgignore, split, include large files).
    #[arg(short, long, global = true, help_heading = "Interaction")]
    pub yes: bool,
    /// Never touch the network: use cached tokenizers only.
    #[arg(long, global = true, help_heading = "Interaction")]
    pub offline: bool,
    /// Colored output: warnings yellow, errors red, Execution-Time green. `auto` = only on a terminal
    /// (honours NO_COLOR).
    #[arg(long, global = true, value_enum, default_value_t = ColorArg::Auto, value_name = "WHEN", help_heading = "Diagnostics")]
    pub color: ColorArg,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum ColorArg {
    /// Color when the stream is a terminal and NO_COLOR is not set.
    Auto,
    /// Always color.
    Always,
    /// Never color.
    Never,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Create or upgrade a .mrgignore for this project.
    Init(InitArgs),
    /// Merge a directory into one document.
    #[command(short_flag = 'm')]
    Merge(MergeCmd),
    /// Shallow-clone a repository (depth 1), merge it, delete the clone.
    #[command(name = "clone", alias = "get")]
    CloneRepo(CloneCmd),
    /// Re-merge a directory, overwriting the previous output without asking.
    #[command(short_flag = 'u')]
    Update(UpdateCmd),
    /// Show the project tree stored in a merged document.
    #[command(alias = "structure")]
    Tree(TreeCmd),
    /// View the file contents stored in a merged document.
    #[command(alias = "file")]
    Show(ShowCmd),
    /// Count tokens of a merged document.
    #[command(short_flag = 'c')]
    Tokens(TokensCmd),
    /// Check the SHA3-256 of a merged document against its header.
    Verify(VerifyCmd),
    /// Add a Nerd Font icon for .mrgignore to your PowerShell profile (Terminal-Icons); asks first.
    SetupIcons(SetupIconsArgs),
    /// Manage the tokenizer cache.
    Tokenizers {
        #[command(subcommand)]
        action: TokenizersCmd,
    },
    /// Print a shell completion script.
    Completions {
        /// Target shell.
        shell: clap_complete::Shell,
    },
    /// Print the man page (requires the `mangen` feature).
    #[command(hide = true)]
    Man,
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// Project directory.
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// Language presets to add (comma separated): rust, python, node, go, jvm, c_cpp, dotnet, php, ruby, swift, dart, devops.
    #[arg(long, value_delimiter = ',', value_name = "NAMES")]
    pub preset: Vec<String>,
    /// Detect presets from marker files (Cargo.toml, package.json, go.mod, ...).
    #[arg(long)]
    pub detect: bool,
    /// List available presets and exit.
    #[arg(long)]
    pub list_presets: bool,
    /// Append patterns that newer templates have and your file lacks (never removes anything).
    #[arg(long)]
    pub upgrade: bool,
    /// Overwrite an existing .mrgignore.
    #[arg(long, conflicts_with = "upgrade")]
    pub force: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum ModeArg {
    /// Complete file contents.
    Full,
    /// Remove comments and blank lines.
    Minify,
    /// Signatures only (functions, types, classes) without bodies.
    Skeleton,
    /// Ask interactively.
    Ask,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum LargeFilesArg {
    /// Ask for every large file (interactive); skips them without a TTY.
    Ask,
    /// Include large files.
    Include,
    /// Skip large files.
    Skip,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum FormatArg {
    /// Markdown code fences (fence length adapts to the content).
    Md,
    /// <file path="..."> elements.
    Xml,
    /// === start path === delimiters (0.1.x style).
    Plain,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum TreeArg {
    /// One directory per line, no pseudo-graphics (fewest tokens).
    Compact,
    /// Classic box-drawing tree.
    Pretty,
    /// Omit the tree.
    None,
}

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
pub enum TreeScopeArg {
    /// Only files that are merged.
    Included,
    /// Also files/dirs that exist but are not merged (marked with `!`); ignored dirs are not traversed.
    All,
}

fn size_parser(s: &str) -> Result<u64, SizeParseError> {
    parse_size(s)
}

#[derive(Args, Debug, Clone)]
pub struct MergeArgs {
    /// Only these files (comma separated or repeated): `*.rs`, `src/**/mod.rs`, `docs/`. Bypasses ignore rules.
    #[arg(long, value_delimiter = ',', value_name = "PATTERNS", help_heading = "Selection")]
    pub include: Vec<String>,
    /// Drop files matching these patterns (same syntax as --include).
    #[arg(long, value_delimiter = ',', value_name = "PATTERNS", help_heading = "Selection")]
    pub exclude: Vec<String>,
    /// Do not apply .gitignore files.
    #[arg(long, help_heading = "Selection")]
    pub no_gitignore: bool,
    /// Do not apply .mrgignore files (project, nested and ~/.config/mrgfile/ignore).
    #[arg(long, help_heading = "Selection")]
    pub no_mrgignore: bool,
    /// Skip hidden files and directories (dot-files).
    #[arg(long, help_heading = "Selection")]
    pub no_hidden: bool,

    /// How file contents are processed.
    #[arg(long, value_enum, default_value_t = ModeArg::Full, help_heading = "Processing")]
    pub mode: ModeArg,
    /// Limit skeleton mode to some paths: `d=src,f=main.rs` (dir / file name globs). Default: all files.
    #[arg(long, value_delimiter = ',', value_name = "SCOPE", help_heading = "Processing")]
    pub skeleton_scope: Vec<String>,

    /// Files larger than this are "large" (`100kb`, `2mb`). Default 100kb.
    #[arg(short = 's', long, value_name = "SIZE", value_parser = size_parser, help_heading = "Size")]
    pub max_file_size: Option<u64>,
    /// What to do with large files.
    #[arg(long, value_enum, help_heading = "Size")]
    pub large_files: Option<LargeFilesArg>,

    /// Output file (`-` = stdout, a directory = default name inside it). Default: ./mrg-<project>.txt
    #[arg(short, long, value_name = "PATH", help_heading = "Output")]
    pub output: Option<PathBuf>,
    /// Layout of the file blocks.
    #[arg(long, value_enum, default_value_t = FormatArg::Md, help_heading = "Output")]
    pub format: FormatArg,
    /// Split into parts of at most N tokens for the heaviest tokenizer (`500K`, `1.2M`). Bare flag = 500K.
    #[arg(long, value_name = "TOKENS", num_args = 0..=1, default_missing_value = "500K", help_heading = "Output")]
    pub split: Option<String>,
    /// Never split, even above the limit.
    #[arg(long, conflicts_with = "split", help_heading = "Output")]
    pub no_split: bool,
    /// Do not touch the project's .gitignore. By default `.mrgignore` and the `mrg-*` outputs are
    /// added to an existing .gitignore (or one next to a `.git`) so they are not committed.
    #[arg(long, help_heading = "Output")]
    pub no_update_gitignore: bool,

    /// Tree layout.
    #[arg(long, value_enum, default_value_t = TreeArg::Compact, help_heading = "Tree")]
    pub tree: TreeArg,
    /// Which entries the tree shows.
    #[arg(long, value_enum, default_value_t = TreeScopeArg::Included, help_heading = "Tree")]
    pub tree_scope: TreeScopeArg,
    /// Maximum directory depth in the tree (`…(+N)` marks hidden entries).
    #[arg(long, value_name = "N", help_heading = "Tree")]
    pub tree_depth: Option<usize>,
    /// With --tree-scope all: count files inside ignored directories (extra directory walk).
    #[arg(long, help_heading = "Tree")]
    pub count_ignored: bool,

    /// Tokenizers for statistics (comma separated ids/aliases, see `mrg tokenizers list`). Default: 3 main ones; `none` disables token statistics (no downloads).
    #[arg(long, value_delimiter = ',', value_name = "LIST", help_heading = "Tokens")]
    pub tokenizers: Vec<String>,
    /// Do not scan content for secret-looking strings (private keys, AWS/GitHub/Slack tokens).
    #[arg(long, help_heading = "Safety")]
    pub no_secret_scan: bool,
}

#[derive(Args, Debug)]
pub struct MergeCmd {
    /// Directory to merge (asked interactively when omitted in a terminal; `.` otherwise).
    pub dir: Option<PathBuf>,
    #[command(flatten)]
    pub args: MergeArgs,
}

#[derive(Args, Debug)]
pub struct UpdateCmd {
    /// Directory to merge again.
    pub dir: Option<PathBuf>,
    #[command(flatten)]
    pub args: MergeArgs,
}

#[derive(Args, Debug)]
pub struct CloneCmd {
    /// Repository URL (https, ssh, git, file).
    pub url: String,
    /// Branch, tag or commit to check out (default: remote HEAD).
    #[arg(long, value_name = "REF")]
    pub rev: Option<String>,
    /// Directory for the output (default: current directory). The clone itself is temporary.
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
    #[command(flatten)]
    pub args: MergeArgs,
}

#[derive(Args, Debug)]
pub struct TreeCmd {
    /// Merged document (default: newest mrg-*.txt in the current directory).
    pub file: Option<PathBuf>,
    /// Print one path per line instead of the stored tree.
    #[arg(long)]
    pub paths: bool,
}

#[derive(Args, Debug)]
pub struct ShowCmd {
    /// Merged document (default: newest mrg-*.txt in the current directory).
    pub file: Option<PathBuf>,
    /// Print the whole file without the full-screen viewer.
    #[arg(long)]
    pub raw: bool,
}

#[derive(Args, Debug)]
pub struct TokensCmd {
    /// Document or any text file (default: newest mrg-*.txt in the current directory).
    pub file: Option<PathBuf>,
    /// Tokenizer ids/aliases (comma separated). Without it: pick interactively, or the 3 main ones.
    #[arg(long, value_delimiter = ',', value_name = "LIST", conflicts_with = "all")]
    pub model: Vec<String>,
    /// Use every tokenizer family (one entry per family).
    #[arg(long)]
    pub all: bool,
}

#[derive(Args, Debug)]
pub struct SetupIconsArgs {
    /// PowerShell profile to edit (default: `$PROFILE` as reported by `pwsh`, then `powershell`).
    #[arg(long, value_name = "FILE")]
    pub profile: Option<PathBuf>,
    /// Show the block that would be written and exit; nothing is changed.
    #[arg(long)]
    pub dry_run: bool,
    /// Remove the block added earlier (a backup `<profile>.mrg-bak` is kept).
    #[arg(long)]
    pub remove: bool,
}

#[derive(Args, Debug)]
pub struct VerifyCmd {
    /// Merged documents to verify.
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum TokenizersCmd {
    /// List tokenizers, families, aliases and cache state.
    List,
    /// Re-download tokenizers (all, or the given ids).
    Update {
        /// Ids/aliases; empty = every cached tokenizer.
        ids: Vec<String>,
    },
    /// Delete the tokenizer cache.
    Clean,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_typical_invocations() {
        let c = Cli::try_parse_from(["mrg", "merge", "proj", "--mode", "minify", "--split", "-o", "x.txt"]).unwrap();
        let Command::Merge(m) = c.command else { panic!() };
        assert_eq!(m.args.mode, ModeArg::Minify);
        assert_eq!(m.args.split.as_deref(), Some("500K"));
        assert_eq!(m.args.output.as_deref(), Some(std::path::Path::new("x.txt")));

        let c = Cli::try_parse_from(["mrg", "-m", "--include", "*.rs,*.toml", "-s", "2mb"]).unwrap();
        let Command::Merge(m) = c.command else { panic!() };
        assert_eq!(m.args.include, ["*.rs", "*.toml"]);
        assert_eq!(m.args.max_file_size, Some(2 * 1024 * 1024));

        let c = Cli::try_parse_from(["mrg", "-m", "proj"]).unwrap();
        assert!(matches!(c.command, Command::Merge(ref m) if m.dir.as_deref() == Some(std::path::Path::new("proj"))));
        assert!(matches!(Cli::try_parse_from(["mrg", "-u", "proj"]).unwrap().command, Command::Update(_)));
        let c = Cli::try_parse_from(["mrg", "-c", "doc.txt", "--all"]).unwrap();
        assert!(matches!(c.command, Command::Tokens(ref t) if t.all));
        assert!(matches!(Cli::try_parse_from(["mrg", "--color", "never", "-m"]).unwrap().command, Command::Merge(_)));
        // 0.1.x spellings are gone
        assert!(Cli::try_parse_from(["mrg", "combine", "."]).is_err());
        assert!(Cli::try_parse_from(["mrg", "--pattern-min", "-m"]).is_err());

        assert!(Cli::try_parse_from(["mrg", "merge", "--split", "1M", "--no-split"]).is_err());
        assert!(Cli::try_parse_from(["mrg", "tokens", "--all", "--model", "gpt4o"]).is_err());
    }
}
