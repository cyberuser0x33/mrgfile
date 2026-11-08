//! Terminal interaction: output channel, prompts, progress, pager, highlighting.

pub mod color;
pub mod highlight;
pub mod pager;
pub mod progress;
pub mod prompt;

use crate::util::timer::Stopwatch;

/// Output channel. Status goes to stdout, except when the document itself is written
/// to stdout (`-o -`), then everything is redirected to stderr.
#[derive(Clone, Copy, Debug)]
pub struct Ui {
    pub quiet: bool,
    pub verbose: bool,
    pub debug: bool,
    pub status_to_stderr: bool,
}

impl Ui {
    pub fn info(&self, msg: &str) {
        if self.quiet {
            return;
        }
        if self.status_to_stderr {
            eprintln!("{msg}");
        } else {
            println!("{msg}");
        }
    }

    /// Always printed (final results such as `Execution-Time`), even with `--quiet`.
    pub fn result(&self, msg: &str) {
        if self.status_to_stderr {
            eprintln!("{msg}");
        } else {
            println!("{msg}");
        }
    }

    /// `warning: ...` on stderr, yellow.
    pub fn warn(&self, msg: &str) {
        if !self.quiet {
            eprintln!("{}", color::paint(color::Stream::Err, color::YELLOW, &format!("warning: {msg}")));
        }
    }

    /// The final `Execution-Time: ...` line (green); printed even with `--quiet`.
    pub fn exec_time(&self, msg: &str) {
        if self.status_to_stderr {
            eprintln!("{}", color::paint(color::Stream::Err, color::GREEN, msg));
        } else {
            println!("{}", color::paint(color::Stream::Out, color::GREEN, msg));
        }
    }

    pub fn verbose(&self, msg: &str) {
        if self.verbose || self.debug {
            eprintln!("{msg}");
        }
    }

    pub fn debug(&self, msg: &str) {
        if self.debug {
            eprintln!("[debug] {msg}");
        }
    }

    pub fn print_phases(&self, sw: &Stopwatch) {
        if !self.debug {
            return;
        }
        let parts: Vec<String> =
            sw.laps().iter().map(|(n, d)| format!("{n} {}", crate::util::timer::format_duration(*d))).collect();
        eprintln!("[debug] phases: {}", parts.join(" | "));
    }
}
