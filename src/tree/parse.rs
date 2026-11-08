//! Parsers for both tree styles. Used by `mrg tree --paths`, `mrg show`, and round-trip tests.

use super::{Kind, Style};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub path: String,
    pub kind: Kind,
    /// File count for ignored dirs / `*.ext×N!` groups.
    pub count: Option<u32>,
}

/// Guesses the style of a rendered tree.
pub fn detect(text: &str) -> Style {
    if text.contains("├── ") || text.contains("└── ") { Style::Pretty } else { Style::Compact }
}

pub fn parse_auto(text: &str) -> Vec<Parsed> {
    match detect(text) {
        Style::Pretty => parse_pretty(text),
        _ => parse_compact(text),
    }
}

// ---------------------------------------------------------------- compact

pub fn parse_compact(text: &str) -> Vec<Parsed> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((dir_part, rest)) = line.split_once("/:") else { continue };
        let dir = if dir_part == "." { "" } else { dir_part };
        let tokens = tokenize(rest);
        if tokens.is_empty() {
            if !dir.is_empty() {
                out.push(Parsed { path: dir.to_string(), kind: Kind::Dir, count: None });
            }
            continue;
        }
        for tok in tokens {
            push_token(&mut out, dir, &tok);
        }
    }
    out
}

struct Token {
    name: String,
    /// `true` when the name was quoted (so it cannot be an ext group / range).
    quoted: bool,
    tail: String,
}

fn tokenize(rest: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = rest.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let mut name = String::new();
        let mut quoted = false;
        if c == '"' {
            quoted = true;
            chars.next();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => {
                        if let Some(n) = chars.next() {
                            name.push(n);
                        }
                    }
                    '"' => break,
                    _ => name.push(c),
                }
            }
        }
        let mut tail = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() {
                break;
            }
            if quoted {
                tail.push(c)
            } else {
                name.push(c)
            }
            chars.next();
        }
        out.push(Token { name, quoted, tail });
    }
    out
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") }
}

/// Splits `name` + marker suffix (unquoted tokens carry the marker inside `name`).
fn split_marker(tok: &Token) -> (String, Kind, Option<u32>) {
    let raw = if tok.quoted { tok.tail.as_str() } else { tok.name.as_str() };
    let base = if tok.quoted { tok.name.clone() } else { String::new() };

    // quoted: name in `name`, marker in `tail`
    if tok.quoted {
        return match raw {
            "" => (base, Kind::File, None),
            "!" => (base, Kind::Skipped, None),
            t if t.starts_with("/!") => (base, Kind::IgnoredDir, parse_count(&t[2..])),
            _ => (format!("{base}{raw}"), Kind::File, None),
        };
    }
    // unquoted
    if let Some(i) = raw.rfind("/!") {
        let after = &raw[i + 2..];
        if after.is_empty() || (after.starts_with('(') && after.ends_with(')')) {
            return (raw[..i].to_string(), Kind::IgnoredDir, parse_count(after));
        }
    }
    if let Some(stripped) = raw.strip_suffix('!') {
        return (stripped.to_string(), Kind::Skipped, None);
    }
    (raw.to_string(), Kind::File, None)
}

fn parse_count(s: &str) -> Option<u32> {
    s.trim_matches(['(', ')']).parse().ok()
}

fn push_token(out: &mut Vec<Parsed>, dir: &str, tok: &Token) {
    if !tok.quoted && tok.name.starts_with("…(+") {
        return; // depth marker
    }
    let (name, kind, count) = split_marker(tok);

    if !tok.quoted {
        // `*.ext×N!`
        if name.starts_with('*') {
            if let Some((pat, n)) = name.split_once('×') {
                out.push(Parsed { path: join(dir, pat), kind: Kind::Skipped, count: n.parse().ok() });
                return;
            }
        }
        // `prefix{a..b}suffix`
        if let (Some(o), Some(c)) = (name.find('{'), name.find('}')) {
            if o < c {
                if let Some((a, b)) = name[o + 1..c].split_once("..") {
                    if let (Ok(lo), Ok(hi)) = (a.parse::<u64>(), b.parse::<u64>()) {
                        let (pre, suf, w) = (&name[..o], &name[c + 1..], a.len());
                        for v in lo..=hi {
                            out.push(Parsed { path: join(dir, &format!("{pre}{v:0w$}{suf}")), kind, count: None });
                        }
                        return;
                    }
                }
            }
        }
    }
    out.push(Parsed { path: join(dir, &name), kind, count });
}

// ----------------------------------------------------------------- pretty

pub fn parse_pretty(text: &str) -> Vec<Parsed> {
    let mut entries: Vec<(usize, String)> = Vec::new();
    for line in text.lines().skip(1) {
        let mut rest = line;
        let mut depth = 0;
        while let Some(r) = rest.strip_prefix("│   ").or_else(|| rest.strip_prefix("    ")) {
            rest = r;
            depth += 1;
        }
        let Some(name) = rest.strip_prefix("├── ").or_else(|| rest.strip_prefix("└── ")) else { continue };
        entries.push((depth, name.to_string()));
    }

    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    for (idx, (depth, raw)) in entries.iter().enumerate() {
        stack.truncate(*depth);
        let is_dir = entries.get(idx + 1).is_some_and(|(d, _)| d > depth);
        let tok = Token { name: raw.clone(), quoted: false, tail: String::new() };
        let (name, mut kind, count) = split_marker(&tok);
        if is_dir && kind == Kind::File {
            kind = Kind::Dir;
        }
        stack.push(name.clone());
        if kind != Kind::Dir && !name.starts_with("…(+") {
            out.push(Parsed { path: stack.join("/"), kind, count });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{Item, RenderOpts, Style, render};

    fn paths(p: &[Parsed]) -> Vec<(String, Kind)> {
        p.iter().map(|x| (x.path.clone(), x.kind)).collect()
    }

    fn sample() -> Vec<Item<'static>> {
        vec![
            Item::new("Cargo.toml", Kind::File),
            Item::new("src/main.rs", Kind::File),
            Item::new("src/my file.rs", Kind::File),
            Item::new("src/cli/args.rs", Kind::File),
            Item::new("empty", Kind::Dir),
            Item::new("logo.png", Kind::Skipped),
            Item { path: "node_modules", kind: Kind::IgnoredDir, count: Some(42) },
            Item::new("target", Kind::IgnoredDir),
        ]
    }

    #[test]
    fn compact_round_trip() {
        let items = sample();
        let mut s = String::new();
        render(&items, "p", RenderOpts { style: Style::Compact, depth: None }, &mut s);
        let mut got = paths(&parse_compact(&s));
        let mut want: Vec<_> = items.iter().map(|i| (i.path.to_string(), i.kind)).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want);
        let nm = parse_compact(&s).into_iter().find(|p| p.path == "node_modules").unwrap();
        assert_eq!(nm.count, Some(42));
    }

    #[test]
    fn compact_ranges_expand() {
        let v: Vec<String> = (1..=6).map(|n| format!("img/f_{n:02}.png")).collect();
        let items: Vec<Item<'_>> = v.iter().map(|p| Item::new(p, Kind::File)).collect();
        let mut s = String::new();
        render(&items, "p", RenderOpts::default(), &mut s);
        assert!(s.contains("{01..06}"));
        let mut got: Vec<_> = parse_compact(&s).into_iter().map(|p| p.path).collect();
        got.sort();
        assert_eq!(got, v);
    }

    #[test]
    fn pretty_round_trip_for_files() {
        let items = vec![
            Item::new("Cargo.toml", Kind::File),
            Item::new("src/main.rs", Kind::File),
            Item::new("src/cli/args.rs", Kind::File),
            Item::new("logo.png", Kind::Skipped),
        ];
        let mut s = String::new();
        render(&items, "proj", RenderOpts { style: Style::Pretty, depth: None }, &mut s);
        assert_eq!(detect(&s), Style::Pretty);
        let mut got = paths(&parse_auto(&s));
        let mut want: Vec<_> = items.iter().map(|i| (i.path.to_string(), i.kind)).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn depth_marker_ignored_by_parser() {
        let items = [Item::new("a/b/c.rs", Kind::File), Item::new("a/x.rs", Kind::File)];
        let mut s = String::new();
        render(&items, "p", RenderOpts { style: Style::Compact, depth: Some(1) }, &mut s);
        assert_eq!(paths(&parse_compact(&s)), vec![("a/x.rs".to_string(), Kind::File)]);
    }
}
