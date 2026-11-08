//! Grammar-free processing used when no tree-sitter grammar is available.
//! Single pass state machines, no regex, output written into a caller supplied buffer.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentStyle {
    /// `// ...` and `/* ... */`
    CLike {
        line: bool,
    },
    /// `# ...`
    Hash,
    /// `<!-- ... -->`
    Html,
    None,
}

pub fn comment_style(ext: &str) -> CommentStyle {
    match ext {
        "rs" | "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "go" | "java" | "kt" | "kts" | "c" | "h" | "cc"
        | "cpp" | "cxx" | "hpp" | "hh" | "cs" | "swift" | "scala" | "dart" | "php" | "scss" | "less" | "proto"
        | "gradle" => CommentStyle::CLike { line: true },
        "css" => CommentStyle::CLike { line: false },
        "py" | "sh" | "bash" | "zsh" | "yaml" | "yml" | "toml" | "rb" | "r" | "pl" | "ps1" | "mk" | "tf"
        | "dockerfile" => CommentStyle::Hash,
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => CommentStyle::Html,
        _ => CommentStyle::None,
    }
}

fn skip_string(b: &[u8], start: usize, triple_ok: bool) -> usize {
    let q = b[start];
    if triple_ok && b.get(start + 1) == Some(&q) && b.get(start + 2) == Some(&q) {
        let mut j = start + 3;
        while j < b.len() {
            if b[j] == b'\\' {
                j += 2;
            } else if b[j] == q && b.get(j + 1) == Some(&q) && b.get(j + 2) == Some(&q) {
                return j + 3;
            } else {
                j += 1;
            }
        }
        return b.len();
    }
    let multiline = q == b'`';
    let mut j = start + 1;
    while j < b.len() {
        match b[j] {
            b'\\' => j += 2,
            c if c == q => return j + 1,
            b'\n' if !multiline => return j,
            _ => j += 1,
        }
    }
    b.len()
}

/// Is the `'` at `i` a char literal (`'x'`, `'\n'`) rather than a Rust lifetime?
fn is_char_literal(b: &[u8], i: usize) -> bool {
    match b.get(i + 1) {
        Some(b'\\') => true,
        Some(_) => {
            // one (possibly multi-byte) char followed by a closing quote
            let mut k = i + 2;
            while k < b.len() && (b[k] & 0xC0) == 0x80 {
                k += 1;
            }
            b.get(k) == Some(&b'\'')
        }
        None => false,
    }
}

/// Removes comments and blank lines. Indentation is preserved (Python/YAML stay valid).
pub fn minify(src: &str, ext: &str, out: &mut String) {
    let style = comment_style(ext);
    let mut stripped = String::with_capacity(src.len());
    strip_comments(src, ext, style, &mut stripped);
    normalize_lines(&stripped, out);
}

fn strip_comments(src: &str, ext: &str, style: CommentStyle, out: &mut String) {
    if style == CommentStyle::None {
        out.push_str(src);
        return;
    }
    let b = src.as_bytes();
    let rust = ext == "rs";
    let py = ext == "py";
    let backtick_strings = matches!(ext, "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "go");
    let mut copy_from = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match (style, c) {
            (CommentStyle::CLike { .. }, b'"') => i = skip_string(b, i, false),
            (CommentStyle::CLike { .. }, b'\'') => {
                if !rust || is_char_literal(b, i) {
                    i = skip_string(b, i, false);
                } else {
                    i += 1;
                }
            }
            (CommentStyle::CLike { .. }, b'`') if backtick_strings => i = skip_string(b, i, false),
            (CommentStyle::CLike { line }, b'/') if line && b.get(i + 1) == Some(&b'/') => {
                out.push_str(&src[copy_from..i]);
                i = memchr::memchr(b'\n', &b[i..]).map_or(b.len(), |p| i + p);
                copy_from = i;
            }
            (CommentStyle::CLike { .. }, b'/') if b.get(i + 1) == Some(&b'*') => {
                out.push_str(&src[copy_from..i]);
                let end = find_sub(b, i + 2, b"*/").map_or(b.len(), |p| p + 2);
                let end = join_gap(src, out, i, end);
                i = end;
                copy_from = end;
            }
            (CommentStyle::Hash, b'"' | b'\'') => i = skip_string(b, i, py),
            (CommentStyle::Hash, b'#') => {
                let at_boundary = i == 0 || matches!(b[i - 1], b' ' | b'\t' | b'\n');
                let shebang = i == 0 && b.get(1) == Some(&b'!');
                if at_boundary && !shebang {
                    out.push_str(&src[copy_from..i]);
                    i = memchr::memchr(b'\n', &b[i..]).map_or(b.len(), |p| i + p);
                    copy_from = i;
                } else {
                    i += 1;
                }
            }
            (CommentStyle::Html, b'<') if b[i..].starts_with(b"<!--") => {
                out.push_str(&src[copy_from..i]);
                let end = find_sub(b, i + 4, b"-->").map_or(b.len(), |p| p + 3);
                let end = join_gap(src, out, i, end);
                i = end;
                copy_from = end;
            }
            _ => i += 1,
        }
    }
    out.push_str(&src[copy_from..]);
}

fn find_sub(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    memchr::memmem::find(hay.get(from..)?, needle).map(|p| p + from)
}

/// After removing `[start, end)` keep tokens apart (`a/**/b` must not become `ab`) and avoid
/// doubled blanks (`x; /* c */ y` -> `x; y`). Returns the (possibly advanced) resume offset.
fn join_gap(src: &str, out: &mut String, start: usize, end: usize) -> usize {
    let prev = out.chars().next_back();
    let next = src[end..].chars().next();
    let prev_ws = prev.is_none_or(char::is_whitespace);
    let next_ws = next.is_none_or(char::is_whitespace);
    if !prev_ws && !next_ws && start < end {
        out.push(' ');
    } else if matches!(prev, Some(' ' | '\t')) && matches!(next, Some(' ' | '\t')) {
        return end + 1;
    }
    end
}

/// Trims trailing whitespace and drops empty lines.
pub fn normalize_lines(src: &str, out: &mut String) {
    for line in src.lines() {
        let t = line.trim_end();
        if !t.is_empty() {
            out.push_str(t);
            out.push('\n');
        }
    }
}

// ----------------------------------------------------------------- skeleton

/// Keeps only declaration lines (fallback skeleton).
pub fn skeleton(src: &str, ext: &str, out: &mut String) {
    for line in src.lines() {
        let t = line.trim();
        if !t.is_empty() && is_declaration(t, ext) {
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
}

fn is_declaration(t: &str, ext: &str) -> bool {
    let (mods, kws): (&[&str], &[&str]) = match ext {
        "rs" => (
            &["pub", "async", "const", "unsafe", "extern", "default"],
            &["fn", "struct", "enum", "impl", "trait", "mod", "union"],
        ),
        "py" => (&["async"], &["def", "class"]),
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" => (
            &["export", "default", "async", "declare", "abstract"],
            &["function", "class", "interface", "type", "enum", "namespace"],
        ),
        "go" => (&[], &["func", "type"]),
        "java" | "kt" | "cs" | "cpp" | "cc" | "cxx" | "hpp" | "h" | "c" | "swift" | "scala" | "php" => {
            return is_c_family_declaration(t);
        }
        _ => (&["pub", "async", "export"], &["def", "class", "fn", "func", "function", "struct"]),
    };
    let mut words = t.split_whitespace().peekable();
    while let Some(w) = words.next() {
        let base = w.split(['(', '<']).next().unwrap_or(w);
        if kws.contains(&base) {
            return true;
        }
        if mods.contains(&base) {
            if base == "extern" && words.peek().is_some_and(|n| n.starts_with('"')) {
                words.next();
            }
            continue;
        }
        return false;
    }
    false
}

fn is_c_family_declaration(t: &str) -> bool {
    const TYPE_KWS: &[&str] = &["class", "struct", "interface", "enum", "namespace", "record", "trait", "object"];
    if t.split_whitespace().take(4).any(|w| TYPE_KWS.contains(&w.trim_end_matches('{'))) {
        return true;
    }
    const START: &[&str] = &[
        "public",
        "private",
        "protected",
        "internal",
        "static",
        "virtual",
        "override",
        "void",
        "func",
        "fun",
        "int",
        "long",
        "bool",
        "float",
        "double",
        "string",
        "char",
        "auto",
        "inline",
        "final",
    ];
    let first = t.split_whitespace().next().unwrap_or("");
    START.contains(&first) && t.contains('(') && (t.ends_with('{') || t.ends_with(')') || t.ends_with(';'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn min(src: &str, ext: &str) -> String {
        let mut o = String::new();
        minify(src, ext, &mut o);
        o
    }

    #[test]
    fn c_like_comments() {
        let src = "fn main() { // hi\n    let url = \"http://x.y\"; /* block\n spans */ let a = 1;\n}\n\n";
        assert_eq!(min(src, "go"), "fn main() {\n    let url = \"http://x.y\"; let a = 1;\n}\n");
    }

    #[test]
    fn rust_lifetimes_do_not_start_strings() {
        let src = "fn f<'a>(x: &'a str) -> &'a str { x } // tail\nlet c = '/'; // c\n";
        assert_eq!(min(src, "rs"), "fn f<'a>(x: &'a str) -> &'a str { x }\nlet c = '/';\n");
    }

    #[test]
    fn tokens_are_not_glued() {
        assert_eq!(min("a/**/b\n", "c"), "a b\n");
    }

    #[test]
    fn hash_comments() {
        let src = "#!/bin/sh\n# note\nx=1 # tail\ny=\"a # b\"\nz=$#\n";
        assert_eq!(min(src, "sh"), "#!/bin/sh\nx=1\ny=\"a # b\"\nz=$#\n");
        let py = "def f():\n    \"\"\"doc # not comment\"\"\"\n    return 1  # c\n";
        assert_eq!(min(py, "py"), "def f():\n    \"\"\"doc # not comment\"\"\"\n    return 1\n");
    }

    #[test]
    fn yaml_hash_inside_value_kept() {
        assert_eq!(min("a: b#c\nd: e # x\n", "yaml"), "a: b#c\nd: e\n");
    }

    #[test]
    fn html_and_css() {
        assert_eq!(min("<p>a</p><!-- x -->\n<b/>\n", "html"), "<p>a</p>\n<b/>\n");
        assert_eq!(min("a{background:url(//cdn/x.png)} /* c */\n", "css"), "a{background:url(//cdn/x.png)}\n");
    }

    #[test]
    fn unknown_ext_only_normalizes() {
        assert_eq!(min("a  \n\n\nb\n", "txt"), "a\nb\n");
    }

    #[test]
    fn skeleton_rust_and_python() {
        let rs = "use std::io;\npub async fn run() {\n  let x = 1;\n}\nstruct A;\nconst X: u32 = 1;\nimpl A {\n}\n";
        let mut o = String::new();
        skeleton(rs, "rs", &mut o);
        assert_eq!(o, "pub async fn run() {\nstruct A;\nimpl A {\n");
        let py = "import os\nclass A:\n    async def m(self):\n        x = 1\n";
        let mut o = String::new();
        skeleton(py, "py", &mut o);
        assert_eq!(o, "class A:\n    async def m(self):\n");
    }

    #[test]
    fn skeleton_c_family() {
        let java = "package a;\npublic class A {\n  private int x;\n  public void run(int a) {\n  }\n}\n";
        let mut o = String::new();
        skeleton(java, "java", &mut o);
        assert_eq!(o, "public class A {\n  public void run(int a) {\n");
    }
}
