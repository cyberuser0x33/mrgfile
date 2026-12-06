//! Argument parsing and dispatch. The only layer that knows about process-level concerns
//! (TTY detection, colors); it returns errors instead of exiting.

pub mod args;
pub mod help;

use crate::app::{self, Ctx};
use crate::error::{MrgError, Result};
use crate::ui::{
    Ui, color,
    prompt::{AutoPrompter, Prompter, TtyPrompter},
};
use args::{Cli, Command};
use clap::{CommandFactory, FromArgMatches};
use std::ffi::OsString;
use std::io::IsTerminal;

/// `mrg --version` (before the first non-flag argument). Handled here, not by clap, so the first
/// line does not start with the program name.
fn wants_long_version(argv: &[OsString]) -> bool {
    for a in argv.iter().skip(1) {
        if a == "--version" {
            return true;
        }
        if !a.to_string_lossy().starts_with('-') {
            return false;
        }
    }
    false
}

pub fn run(argv: Vec<OsString>) -> Result<()> {
    if wants_long_version(&argv) {
        println!("{}", crate::LONG_VERSION);
        return Ok(());
    }
    let cli = match parse(argv) {
        Ok(c) => c,
        Err(e) => {
            let code = if e.use_stderr() { 2 } else { 0 };
            let _ = e.print();
            return if code == 0 { Ok(()) } else { Err(MrgError::Reported(code)) };
        }
    };

    let g = &cli.global;
    color::set_choice(match g.color {
        args::ColorArg::Auto => color::Choice::Auto,
        args::ColorArg::Always => color::Choice::Always,
        args::ColorArg::Never => color::Choice::Never,
    });
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let prompter: Box<dyn Prompter> = if tty && !g.non_interactive && !g.yes {
        Box::new(TtyPrompter)
    } else {
        Box::new(AutoPrompter { assume_yes: g.yes })
    };
    let mut ctx = Ctx {
        ui: Ui { quiet: g.quiet, verbose: g.verbose, debug: g.debug, status_to_stderr: false },
        prompter,
        yes: g.yes,
        offline: g.offline,
    };

    // The tip about `setup-icons` follows commands that deal with `.mrgignore`, and only on success.
    let hint = matches!(cli.command, Command::Init(_) | Command::Merge(_) | Command::Update(_) | Command::CloneRepo(_));
    let result = dispatch(cli.command, &mut ctx);
    if result.is_ok() && hint {
        app::icons::maybe_hint(&ctx);
    }
    result
}

fn dispatch(command: Command, ctx: &mut Ctx) -> Result<()> {
    match command {
        Command::Init(a) => app::init::run(&a, ctx),
        Command::Merge(c) => {
            let dir = match c.dir {
                Some(d) => d,
                None => app::pick_directory(ctx)?,
            };
            app::merge::run(merge_request(dir, &c.args, false), ctx).map(|_| ())
        }
        Command::Update(c) => {
            let dir = match c.dir {
                Some(d) => d,
                None => app::pick_directory(ctx)?,
            };
            app::merge::run(merge_request(dir, &c.args, true), ctx).map(|_| ())
        }
        Command::CloneRepo(c) => app::clone::run(&c, ctx).map(|_| ()),
        Command::Tree(c) => app::tree::run(&c, ctx),
        Command::Show(c) => app::show::run(&c, ctx),
        Command::Tokens(c) => app::tokens::run(&c, ctx),
        Command::Verify(c) => app::verify::run(&c, ctx),
        Command::SetupIcons(a) => app::icons::run(&a, ctx),
        Command::Tokenizers { action } => app::tokenizers::run(&action, ctx),
        Command::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "mrg", &mut std::io::stdout());
            Ok(())
        }
        Command::Man => man(),
    }
}

/// Parses `argv`. The root help (`mrg -h`, `mrg --help`, bare `mrg`) gets the list of every flag of
/// every command appended; it is generated only when help can actually be shown.
fn parse(argv: Vec<OsString>) -> std::result::Result<Cli, clap::Error> {
    let wants_help = argv.len() <= 1 || argv.iter().skip(1).any(|a| a == "-h" || a == "--help" || a == "help");
    let mut cmd = Cli::command();
    if wants_help {
        cmd = cmd.after_help(help::all_flags());
    }
    let mut matches = cmd.try_get_matches_from_mut(argv)?;
    Cli::from_arg_matches_mut(&mut matches)
}

fn merge_request(root: std::path::PathBuf, args: &args::MergeArgs, is_update: bool) -> app::merge::MergeRequest<'_> {
    app::merge::MergeRequest {
        root,
        project: None,
        source: None,
        args,
        is_update,
        ephemeral_root: false,
        out_dir: None,
    }
}

#[cfg(feature = "mangen")]
fn man() -> Result<()> {
    clap_mangen::Man::new(Cli::command()).render(&mut std::io::stdout())?;
    Ok(())
}

#[cfg(not(feature = "mangen"))]
fn man() -> Result<()> {
    Err(MrgError::usage("built without the `mangen` feature"))
}
