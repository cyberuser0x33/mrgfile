//! Interactive questions behind a trait, so logic and tests never touch a TTY.

use crate::error::{MrgError, Result};
use dialoguer::{Confirm, Select, theme::ColorfulTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LargeChoice {
    Include,
    Skip,
    Overview,
}

pub trait Prompter {
    /// `true` when a human can answer.
    fn interactive(&self) -> bool;
    fn confirm(&mut self, msg: &str, default: bool) -> Result<bool>;
    fn select(&mut self, msg: &str, items: &[String], default: usize) -> Result<usize>;
    fn large_file(&mut self, rel: &str, size: &str, limit: &str) -> Result<LargeChoice>;
}

fn map_err(e: dialoguer::Error) -> MrgError {
    let dialoguer::Error::IO(io) = e;
    if io.kind() == std::io::ErrorKind::Interrupted { MrgError::Cancelled } else { MrgError::IoPlain(io) }
}

/// Real terminal.
pub struct TtyPrompter;

impl Prompter for TtyPrompter {
    fn interactive(&self) -> bool {
        true
    }

    fn confirm(&mut self, msg: &str, default: bool) -> Result<bool> {
        Confirm::with_theme(&ColorfulTheme::default()).with_prompt(msg).default(default).interact().map_err(map_err)
    }

    fn select(&mut self, msg: &str, items: &[String], default: usize) -> Result<usize> {
        Select::with_theme(&ColorfulTheme::default())
            .with_prompt(msg)
            .items(items)
            .default(default.min(items.len().saturating_sub(1)))
            .interact()
            .map_err(map_err)
    }

    fn large_file(&mut self, rel: &str, size: &str, limit: &str) -> Result<LargeChoice> {
        use console::{Key, Term};
        let term = Term::stderr();
        let prompt = format!("File '{rel}' is {size} (limit {limit}). Include? [y]es / [n]o / [o]verview");
        loop {
            term.write_str(&format!("{prompt} "))?;
            let key = term.read_key().map_err(|e| {
                if e.kind() == std::io::ErrorKind::Interrupted { MrgError::Cancelled } else { MrgError::IoPlain(e) }
            })?;
            term.write_line("")?;
            match key {
                Key::Char('y' | 'Y') | Key::Enter => return Ok(LargeChoice::Include),
                Key::Char('n' | 'N') | Key::Escape => return Ok(LargeChoice::Skip),
                Key::Char('o' | 'O') => return Ok(LargeChoice::Overview),
                _ => {}
            }
        }
    }
}

/// No TTY / `--non-interactive` / `--yes`: never blocks.
pub struct AutoPrompter {
    pub assume_yes: bool,
}

impl Prompter for AutoPrompter {
    fn interactive(&self) -> bool {
        false
    }

    fn confirm(&mut self, _msg: &str, default: bool) -> Result<bool> {
        Ok(self.assume_yes || default)
    }

    fn select(&mut self, _msg: &str, _items: &[String], default: usize) -> Result<usize> {
        Ok(default)
    }

    fn large_file(&mut self, _rel: &str, _size: &str, _limit: &str) -> Result<LargeChoice> {
        Ok(if self.assume_yes { LargeChoice::Include } else { LargeChoice::Skip })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_never_blocks() {
        let mut p = AutoPrompter { assume_yes: false };
        assert!(!p.interactive());
        assert!(!p.confirm("x", false).unwrap());
        assert!(p.confirm("x", true).unwrap());
        assert_eq!(p.select("x", &["a".into(), "b".into()], 1).unwrap(), 1);
        assert_eq!(p.large_file("f", "1", "1").unwrap(), LargeChoice::Skip);
        let mut y = AutoPrompter { assume_yes: true };
        assert!(y.confirm("x", false).unwrap());
    }
}
