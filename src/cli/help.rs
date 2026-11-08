//! The flag list appended to the root help (`mrg -h`).
//!
//! It is generated from the clap definition in `args.rs`, so it always lists every flag of every
//! command and can never go out of date. Flags shared by all commands (`-v`, `-q`, `--color`, ...)
//! are shown by clap itself in the "Diagnostics" / "Interaction" sections above it.

use super::args::Cli;
use clap::{Arg, Command, CommandFactory};
use std::fmt::Write as _;

/// Width of the flag column; longer flags put their description on the next line.
const LEFT: usize = 34;
/// Wrap descriptions at this total width.
const WIDTH: usize = 110;

pub fn all_flags() -> String {
    // Built once so global flags, value names and defaults are resolved.
    let mut probe = Cli::command();
    probe.build();

    let mut out = String::from("Flags of every command (`mrg <command> --help` for one command):\n");
    let merge = probe.find_subcommand("merge");
    // Positionals differ per command (`<DIR>` vs `<URL>`), so only real flags are compared.
    let base: Option<Vec<String>> =
        merge.map(|m| shown(m).filter(|a| !a.is_positional()).map(|a| a.get_id().to_string()).collect());
    for sub in visible_subcommands(&probe) {
        let shares_merge = sub.get_name() != "merge" && base.as_ref().is_some_and(|b| covers(sub, b));
        render(sub, "mrg", if shares_merge { base.as_deref() } else { None }, &mut out);
    }
    out.trim_end().to_string()
}

fn visible_subcommands(cmd: &Command) -> impl Iterator<Item = &Command> {
    cmd.get_subcommands().filter(|s| s.get_name() != "help" && !s.is_hide_set())
}

/// Arguments worth listing: not hidden, not the auto-generated help/version, not global.
fn shown(cmd: &Command) -> impl Iterator<Item = &Arg> {
    cmd.get_arguments()
        .filter(|a| !a.is_hide_set() && !a.is_global_set() && !matches!(a.get_id().as_str(), "help" | "version"))
}

/// Does `cmd` accept every argument of `base` (i.e. flatten the same option group)?
fn covers(cmd: &Command, base: &[String]) -> bool {
    !base.is_empty() && base.iter().all(|id| shown(cmd).any(|a| a.get_id().as_str() == id))
}

fn render(cmd: &Command, prefix: &str, base: Option<&[String]>, out: &mut String) {
    let name = format!("{prefix} {}", cmd.get_name());
    let args: Vec<&Arg> =
        shown(cmd).filter(|a| base.is_none_or(|b| !b.iter().any(|id| id == a.get_id().as_str()))).collect();
    let subs: Vec<&Command> = visible_subcommands(cmd).collect();

    // A pure group (`tokenizers`): list its sub-commands instead.
    if args.is_empty() && base.is_none() && !subs.is_empty() {
        for s in subs {
            render(s, &name, None, out);
        }
        return;
    }

    out.push('\n');
    out.push_str(&name);
    if let Some(c) = cmd.get_short_flag() {
        let _ = write!(out, " (-{c})");
    }
    if base.is_some() {
        out.push_str("   + every option of `mrg merge`");
    }
    out.push('\n');
    for a in args {
        line(&left(a), &describe(a), out);
    }
    for s in subs {
        render(s, &name, None, out);
    }
}

fn value_name(a: &Arg) -> String {
    a.get_value_names()
        .and_then(|v| v.first())
        .map(|s| s.as_str().to_string())
        .unwrap_or_else(|| a.get_id().as_str().to_uppercase().replace('-', "_"))
}

fn left(a: &Arg) -> String {
    if a.is_positional() {
        return format!("<{}>", value_name(a));
    }
    let mut s = String::new();
    match (a.get_short(), a.get_long()) {
        (Some(c), Some(l)) => {
            let _ = write!(s, "-{c}, --{l}");
        }
        (None, Some(l)) => {
            let _ = write!(s, "    --{l}");
        }
        (Some(c), None) => {
            let _ = write!(s, "-{c}");
        }
        (None, None) => {}
    }
    if let Some(r) = a.get_num_args().filter(|r| r.takes_values()) {
        let name = value_name(a);
        if r.min_values() == 0 {
            let _ = write!(s, " [{name}]");
        } else {
            let _ = write!(s, " <{name}>");
        }
    }
    s
}

fn describe(a: &Arg) -> String {
    let mut d = a.get_help().map(|h| h.to_string()).unwrap_or_default().replace('\n', " ");
    let values: Vec<String> =
        a.get_possible_values().iter().filter(|v| !v.is_hide_set()).map(|v| v.get_name().to_string()).collect();
    if !values.is_empty() {
        let _ = write!(d, " [values: {}]", values.join("|"));
    }
    // `[default: false]` on plain switches is noise: only show defaults of flags that take a value.
    let takes_value = a.get_num_args().is_some_and(|r| r.takes_values());
    let defaults: Vec<String> = a.get_default_values().iter().map(|v| v.to_string_lossy().into_owned()).collect();
    if takes_value && !defaults.is_empty() {
        let _ = write!(d, " [default: {}]", defaults.join(","));
    }
    d
}

/// `  <left>  <help>`; long flags push the help to the next line. Help is wrapped at `WIDTH`.
fn line(left: &str, help: &str, out: &mut String) {
    let indent = 2 + LEFT + 2;
    let room = WIDTH.saturating_sub(indent).max(30);
    let mut rows = wrap(help, room).into_iter();
    if left.len() <= LEFT {
        let _ = writeln!(out, "  {left:<LEFT$}  {}", rows.next().unwrap_or_default());
    } else {
        let _ = writeln!(out, "  {left}");
    }
    for r in rows {
        let _ = writeln!(out, "{:indent$}{r}", "");
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.len() + 1 + word.len() > width {
            rows.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_on_words() {
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(wrap("", 10), Vec::<String>::new());
        assert_eq!(wrap("toolongword x", 4), ["toolongword", "x"]);
    }

    #[test]
    fn lists_every_flag_and_no_examples() {
        let t = all_flags();
        for needle in [
            "mrg init",
            "--preset",
            "--detect",
            "--list-presets",
            "--upgrade",
            "--force",
            "mrg merge (-m)",
            "--include",
            "--exclude",
            "--no-gitignore",
            "--no-mrgignore",
            "--no-hidden",
            "--mode",
            "--skeleton-scope",
            "-s, --max-file-size",
            "--large-files",
            "-o, --output",
            "--format",
            "--split",
            "--no-split",
            "--no-update-gitignore",
            "--tree ",
            "--tree-scope",
            "--tree-depth",
            "--count-ignored",
            "--tokenizers",
            "--no-secret-scan",
            "mrg update (-u)",
            "mrg clone",
            "--rev",
            "--out",
            "mrg tree",
            "--paths",
            "mrg show",
            "--raw",
            "mrg tokens (-c)",
            "--model",
            "--all",
            "mrg verify",
            "mrg tokenizers list",
            "mrg tokenizers update",
            "mrg tokenizers clean",
            "mrg completions",
        ] {
            assert!(t.contains(needle), "missing `{needle}` in:\n{t}");
        }
        assert!(!t.contains("EXAMPLE") && !t.contains("SHORT FORMS"), "{t}");
        // update/clone reuse the merge options instead of repeating them
        assert_eq!(t.matches("--no-secret-scan").count(), 1, "{t}");
        assert!(t.contains("mrg clone   + every option of `mrg merge`"), "{t}");
        assert!(!t.contains("[default: false]"), "{t}");
        // global flags are printed by clap's own sections, not repeated per command
        assert!(!t.contains("--verbose") && !t.contains("--non-interactive"), "{t}");
    }
}
