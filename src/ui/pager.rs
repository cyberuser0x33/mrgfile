//! Full-screen file viewer (`o` in the large-file prompt, `mrg show`).
//! The terminal is always restored: by `Drop` on every normal/error path and by a panic hook
//! (needed because release builds use `panic = "abort"`, which skips destructors).

use super::highlight::highlight_line;
use crate::error::{MrgError, Result};
use console::{Key, Term};
use std::io::Write;

struct TermGuard {
    term: Term,
}

const ENTER_ALT: &str = "\x1b[?1049h\x1b[?25l";
const LEAVE_ALT: &str = "\x1b[?1049l\x1b[?25h";

impl TermGuard {
    fn enter() -> std::io::Result<Self> {
        let term = Term::stdout();
        term.write_str(ENTER_ALT)?;
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = std::io::stdout().write_all(LEAVE_ALT.as_bytes());
            let _ = std::io::stdout().flush();
            prev(info);
        }));
        Ok(Self { term })
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        let _ = self.term.write_str(LEAVE_ALT);
        let _ = std::panic::take_hook(); // back to the default hook
    }
}

/// Longest prefix of `s` that is at most `max` bytes and ends on a char boundary.
fn clip(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Scrollable view. Keys: Up/Down/PgUp/PgDn/Home/End, `q`/Esc closes. Ctrl-C closes and cancels.
pub fn view(title: &str, ext: &str, text: &str) -> Result<()> {
    let term = Term::stdout();
    if !term.is_term() {
        return Ok(());
    }
    let lines: Vec<&str> = text.lines().collect();
    let _guard = TermGuard::enter()?;
    let mut top = 0usize;
    let mut buf = String::with_capacity(4096);
    loop {
        let (rows, cols) = term.size();
        let page = (rows as usize).saturating_sub(2).max(1);
        buf.clear();
        buf.push_str("\x1b[H\x1b[2J");
        let shown = format!("{title}  [{}-{}/{}]  q: close", top + 1, (top + page).min(lines.len()), lines.len());
        buf.push_str("\x1b[7m");
        buf.extend(shown.chars().take(cols as usize));
        buf.push_str("\x1b[0m\r\n");
        for l in lines.iter().skip(top).take(page) {
            highlight_line(clip(l, cols as usize * 4), ext, &mut buf);
            buf.push_str("\x1b[0m\r\n");
        }
        term.write_str(&buf)?;
        let key = term.read_key().map_err(|e| {
            if e.kind() == std::io::ErrorKind::Interrupted { MrgError::Cancelled } else { MrgError::IoPlain(e) }
        })?;
        let max_top = lines.len().saturating_sub(page);
        match key {
            Key::Char('q') | Key::Escape => return Ok(()),
            Key::ArrowDown | Key::Char('j') => top = (top + 1).min(max_top),
            Key::ArrowUp | Key::Char('k') => top = top.saturating_sub(1),
            Key::PageDown | Key::Char(' ') => top = (top + page).min(max_top),
            Key::PageUp => top = top.saturating_sub(page),
            Key::Home | Key::Char('g') => top = 0,
            Key::End | Key::Char('G') => top = max_top,
            _ => {}
        }
    }
}
