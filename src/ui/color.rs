//! Minimal ANSI coloring on `std` only (no color crates).
//!
//! * `auto` colors a stream only when it is a terminal, `NO_COLOR` is unset and `TERM` is not
//!   `dumb`; `CLICOLOR_FORCE` (non-empty, not `0`) forces colors even into a pipe.
//! * `--color always|never` overrides everything.
//! * Windows: ANSI needs "virtual terminal processing" on the console. Safe Rust cannot call the
//!   console API (`#![forbid(unsafe_code)]`), so terminals known to handle ANSI (Windows
//!   Terminal, VS Code, ConEmu, ANSICON, ...) are detected through their environment variables and
//!   otherwise the console is switched on by running `cmd /C ""` once (cmd enables the mode on the
//!   shared console). If your console still prints raw `←[33m`, use `--color never` or `NO_COLOR=1`.

use std::borrow::Cow;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicU8, Ordering};

pub const RED: &str = "31";
pub const GREEN: &str = "32";
pub const YELLOW: &str = "33";
/// Highlight for file-system paths inside messages and prompts.
pub const PATH: &str = GREEN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Auto = 0,
    Always = 1,
    Never = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Out,
    Err,
}

static CHOICE: AtomicU8 = AtomicU8::new(Choice::Auto as u8);

pub fn set_choice(c: Choice) {
    CHOICE.store(c as u8, Ordering::Relaxed);
}

fn choice() -> Choice {
    match CHOICE.load(Ordering::Relaxed) {
        1 => Choice::Always,
        2 => Choice::Never,
        _ => Choice::Auto,
    }
}

fn env_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty())
}

/// Should text written to `stream` be colored?
pub fn enabled(stream: Stream) -> bool {
    match choice() {
        Choice::Always => true,
        Choice::Never => false,
        Choice::Auto => {
            if env_set("NO_COLOR") {
                return false;
            }
            if std::env::var_os("CLICOLOR_FORCE").is_some_and(|v| !v.is_empty() && v != "0") {
                return true;
            }
            let tty = match stream {
                Stream::Out => std::io::stdout().is_terminal(),
                Stream::Err => std::io::stderr().is_terminal(),
            };
            tty && std::env::var("TERM").map_or(true, |t| t != "dumb") && ansi_ready()
        }
    }
}

#[cfg(not(windows))]
fn ansi_ready() -> bool {
    true
}

#[cfg(windows)]
fn ansi_ready() -> bool {
    use std::sync::OnceLock;
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        const KNOWN: [&str; 5] = ["WT_SESSION", "ANSICON", "ConEmuANSI", "TERM_PROGRAM", "COLORTERM"];
        if KNOWN.iter().any(|k| env_set(k)) {
            return true;
        }
        // Inherited stdio on purpose: cmd must see the real console.
        std::process::Command::new("cmd").args(["/C", ""]).status().is_ok()
    })
}

/// `ESC[<code>m text ESC[0m` (pure; no environment access).
pub fn wrap(code: &str, text: &str) -> String {
    format!("\x1b[{code}m{text}\x1b[0m")
}

/// `ESC[<code>m text ESC[39m`: resets only the foreground, so an enclosing bold/dim style
/// (a dialoguer prompt is bold) is kept after the colored part.
pub fn wrap_fg(code: &str, text: &str) -> String {
    format!("\x1b[{code}m{text}\x1b[39m")
}

/// Like [`paint`], but only the foreground color is reset afterwards.
pub fn paint_fg<'a>(stream: Stream, code: &str, text: &'a str) -> Cow<'a, str> {
    if enabled(stream) { Cow::Owned(wrap_fg(code, text)) } else { Cow::Borrowed(text) }
}

/// Colors `text` for `stream` when colors are enabled there, otherwise returns it untouched.
pub fn paint<'a>(stream: Stream, code: &str, text: &'a str) -> Cow<'a, str> {
    if enabled(stream) { Cow::Owned(wrap(code, text)) } else { Cow::Borrowed(text) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_with_reset() {
        assert_eq!(wrap(YELLOW, "warning: x"), "\u{1b}[33mwarning: x\u{1b}[0m");
        assert_eq!(wrap(GREEN, "ok"), "\u{1b}[32mok\u{1b}[0m");
        assert_eq!(wrap(RED, ""), "\u{1b}[31m\u{1b}[0m");
    }

    #[test]
    fn wrap_fg_keeps_other_attributes() {
        assert_eq!(wrap_fg(PATH, r"E:\proj"), "\u{1b}[32mE:\\proj\u{1b}[39m");
    }

    #[test]
    fn never_and_always_override_the_environment() {
        set_choice(Choice::Never);
        assert_eq!(paint(Stream::Err, RED, "x"), "x");
        set_choice(Choice::Always);
        assert_eq!(paint(Stream::Out, GREEN, "x"), "\u{1b}[32mx\u{1b}[0m");
        set_choice(Choice::Auto);
    }
}
