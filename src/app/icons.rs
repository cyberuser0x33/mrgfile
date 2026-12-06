//! `mrg setup-icons` and the one-time hint that points to it.
//!
//! Icons are drawn by the terminal / editor, not by `mrg`, so the only thing `mrg` can do is write
//! the setting for the user. It never does that on its own: the command shows the exact block,
//! asks, and appends it to the PowerShell profile (an existing profile is never rewritten, except
//! by `--remove`, which keeps a backup).

use super::Ctx;
use crate::cli::args::SetupIconsArgs;
use crate::error::{IoContext, MrgError, Result};
use crate::ui::{self, color::Stream};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Nerd Fonts v3 glyph (U+F0C11), an "m" in a circle.
pub const GLYPH: &str = "nf-md-alpha_m_circle_outline";
const BEGIN: &str = "# >>> mrg icons (managed by `mrg setup-icons`) >>>";
const END: &str = "# <<< mrg icons <<<";

/// The block appended to the profile (LF line endings; converted on write).
fn snippet() -> String {
    let set = format!(
        "    Set-TerminalIconsIcon -FileName '.mrgignore' -Glyph '{GLYPH}' -Force -ErrorAction SilentlyContinue"
    );
    [
        BEGIN,
        "# Nerd Font icon for .mrgignore in Terminal-Icons. Remove with `mrg setup-icons --remove`.",
        "Import-Module Terminal-Icons -ErrorAction SilentlyContinue",
        "if (Get-Command Set-TerminalIconsIcon -ErrorAction SilentlyContinue) {",
        set.as_str(),
        "}",
        END,
    ]
    .join("\n")
}

fn has_block(text: &str) -> bool {
    text.lines().any(|l| l.trim_end() == BEGIN)
}

/// What to append to `existing`: a blank separator line (if the file has content) and the block,
/// in the line-ending style of the file.
fn addition(existing: &str) -> String {
    let eol = if existing.contains("\r\n") || (existing.is_empty() && cfg!(windows)) { "\r\n" } else { "\n" };
    let mut s = String::new();
    if !existing.is_empty() {
        if !existing.ends_with('\n') {
            s.push_str(eol);
        }
        s.push_str(eol);
    }
    s.push_str(&snippet().replace('\n', eol));
    s.push_str(eol);
    s
}

/// `text` without the block (and the blank line that `addition` put before it); `None` if absent.
fn remove_block(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let begin = lines.iter().position(|l| l.trim_end() == BEGIN)?;
    let end = begin + lines[begin..].iter().position(|l| l.trim_end() == END)?;
    let start = if begin > 0 && lines[begin - 1].trim().is_empty() { begin - 1 } else { begin };
    let mut out = String::new();
    out.extend(lines[..start].iter().copied());
    out.extend(lines[end + 1..].iter().copied());
    Some(out)
}

/// `$PROFILE` of the current user, asked from PowerShell itself (7+ first, then Windows PowerShell).
/// The output encoding is forced to UTF-8 so a non-ASCII user name survives the pipe.
fn profile_path(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    const ASK: &str = "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $PROFILE.CurrentUserCurrentHost";
    for shell in ["pwsh", "powershell"] {
        let out = std::process::Command::new(shell)
            .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", ASK])
            .output();
        if let Ok(o) = out
            && o.status.success()
        {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !s.is_empty() {
                return Ok(PathBuf::from(s));
            }
        }
    }
    Err(MrgError::usage("PowerShell was not found; pass the profile file with --profile <FILE>"))
}

fn read_profile(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err(MrgError::usage(format!(
            "{} is not valid UTF-8; not touching it (edit it by hand or pass another --profile)",
            crate::util::path::pretty(path)
        ))),
        Err(e) => Err(MrgError::io(path, e)),
    }
}

/// Asks before changing a file. Without a terminal nothing is changed unless `--yes` was given.
fn consent(ctx: &mut Ctx, question: &str) -> Result<bool> {
    if ctx.yes {
        return Ok(true);
    }
    if !ctx.interactive() {
        ctx.ui.info("[!] Nothing changed: no terminal to ask in (pass --yes to confirm).");
        return Ok(false);
    }
    let ok = ctx.prompter.confirm(question, false)?;
    if !ok {
        ctx.ui.info("[!] Nothing changed.");
    }
    Ok(ok)
}

pub fn run(args: &SetupIconsArgs, ctx: &mut Ctx) -> Result<()> {
    let profile = profile_path(args.profile.as_deref())?;
    let existing = read_profile(&profile)?;
    let shown = ctx.ui.path(&profile);

    if args.remove {
        let Some(text) = remove_block(&existing) else {
            ctx.ui.info(&format!("[=] No mrg icon block in {shown}"));
            return Ok(());
        };
        if args.dry_run {
            ctx.ui.info(&format!("[dry-run] would remove the mrg icon block from {shown}"));
            return Ok(());
        }
        let question = format!("Remove the mrg icon block from {}?", ui::path_on(Stream::Err, &profile));
        if !consent(ctx, &question)? {
            return Ok(());
        }
        let mut backup = profile.clone().into_os_string();
        backup.push(".mrg-bak");
        let backup = PathBuf::from(backup);
        std::fs::copy(&profile, &backup).at(&backup)?;
        std::fs::write(&profile, text).at(&profile)?;
        ctx.ui.info(&format!("[+] Removed the mrg icon block from {shown} (backup: {})", ctx.ui.path(&backup)));
        return Ok(());
    }

    if has_block(&existing) {
        ctx.ui.info(&format!("[=] {shown} already has the mrg icon block"));
        mark_hint_done();
        return Ok(());
    }

    ctx.ui.info(&format!("Profile: {shown}"));
    ctx.ui.info("This block will be appended (the rest of the file is not touched):");
    for line in snippet().lines() {
        ctx.ui.info(&format!("  {line}"));
    }
    if args.dry_run {
        ctx.ui.info("[dry-run] nothing written.");
        return Ok(());
    }
    let question = format!("Append this block to {}?", ui::path_on(Stream::Err, &profile));
    if !consent(ctx, &question)? {
        return Ok(());
    }
    if let Some(dir) = profile.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).at(dir)?;
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&profile).at(&profile)?;
    file.write_all(addition(&existing).as_bytes()).at(&profile)?;
    mark_hint_done();
    ctx.ui.info(&format!("[+] Added the mrg icon block to {shown}"));
    ctx.ui.info("Restart PowerShell (or run `. $PROFILE`). The terminal font must be a Nerd Font v3.");
    ctx.ui.info("Undo: mrg setup-icons --remove");
    Ok(())
}

// ---- one-time hint

fn marker_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("mrgfile").join("icons-hint-shown"))
}

fn hints_disabled() -> bool {
    std::env::var_os("MRG_NO_HINTS").is_some_and(|v| !v.is_empty())
}

/// The hint is never needed again (the user ran `setup-icons`, or has seen the hint once).
pub fn mark_hint_done() {
    if hints_disabled() {
        return;
    }
    if let Some(p) = marker_path()
        && let Some(dir) = p.parent()
        && std::fs::create_dir_all(dir).is_ok()
    {
        let _ = std::fs::write(&p, "1\n");
    }
}

/// Prints a one-line tip, once per user, after a command that deals with `.mrgignore`.
/// Only in an interactive terminal, only where PowerShell is plausible, never with `-q`,
/// `--yes` or `MRG_NO_HINTS`. Changes nothing but the marker file.
pub fn maybe_hint(ctx: &Ctx) {
    if ctx.ui.quiet || ctx.yes || !ctx.interactive() {
        return;
    }
    if hints_disabled() {
        return;
    }
    if !(cfg!(windows) || std::env::var_os("PSModulePath").is_some()) {
        return;
    }
    let Some(marker) = marker_path() else { return };
    // Shown only when the marker can be stored, so the tip can never repeat.
    if !marker.exists()
        && let Some(dir) = marker.parent()
        && std::fs::create_dir_all(dir).is_ok()
        && std::fs::write(&marker, "1\n").is_ok()
    {
        eprintln!(
            "Tip: `mrg setup-icons` adds a Nerd Font icon for .mrgignore to your PowerShell profile \
             (asks first). Shown once; MRG_NO_HINTS=1 silences it."
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_is_ascii_and_framed() {
        let s = snippet();
        assert!(s.is_ascii());
        assert!(s.starts_with(BEGIN) && s.ends_with(END));
        assert!(s.contains(GLYPH) && s.contains("-FileName '.mrgignore'"));
    }

    #[test]
    fn add_then_remove_restores_the_file() {
        for original in ["", "Import-Module Terminal-Icons\n", "a\r\nb\r\n"] {
            let added = format!("{original}{}", addition(original));
            assert!(has_block(&added));
            let expected = if original.is_empty() { "" } else { original };
            assert_eq!(remove_block(&added).as_deref(), Some(expected), "{original:?}");
        }
    }

    #[test]
    fn keeps_the_line_endings_of_the_file() {
        let crlf = addition("a\r\n");
        assert!(crlf.contains("\r\n") && !crlf.replace("\r\n", "").contains('\n'));
        let lf = addition("a\n");
        assert!(!lf.contains('\r'));
    }

    #[test]
    fn file_without_trailing_newline_gets_one() {
        assert!(addition("a").starts_with("\n\n# >>>"));
    }

    #[test]
    fn remove_without_block_is_none() {
        assert_eq!(remove_block("Import-Module x\n"), None);
        assert!(!has_block("Import-Module x\n"));
    }
}
