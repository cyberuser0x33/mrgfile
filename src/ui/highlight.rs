//! Single byte-oriented syntax highlighter (replaces the two `Vec<char>` based ones of 0.1.x).
//! Appends ANSI-colored text to a caller-supplied buffer; no per-character allocation.

const RESET: &str = "\x1b[0m";
const KEYWORD: &str = "\x1b[35m";
const STRING: &str = "\x1b[32m";
const COMMENT: &str = "\x1b[90m";
const NUMBER: &str = "\x1b[33m";

struct Syntax {
    keywords: &'static [&'static str],
    line_comment: &'static str,
}

const RUST: Syntax = Syntax {
    keywords: &[
        "fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "use", "mod", "match", "if", "else", "for",
        "while", "loop", "return", "const", "static", "async", "await", "move", "where", "type", "unsafe", "crate",
        "self", "Self",
    ],
    line_comment: "//",
};
const C_LIKE: Syntax = Syntax {
    keywords: &[
        "function",
        "class",
        "interface",
        "const",
        "let",
        "var",
        "if",
        "else",
        "for",
        "while",
        "return",
        "import",
        "export",
        "from",
        "new",
        "async",
        "await",
        "public",
        "private",
        "static",
        "void",
        "int",
        "func",
        "type",
        "struct",
        "package",
        "switch",
        "case",
        "break",
        "try",
        "catch",
    ],
    line_comment: "//",
};
const PYTHON: Syntax = Syntax {
    keywords: &[
        "def", "class", "import", "from", "if", "elif", "else", "for", "while", "return", "with", "as", "try",
        "except", "finally", "lambda", "yield", "async", "await", "None", "True", "False", "pass", "raise",
    ],
    line_comment: "#",
};
const SHELL: Syntax = Syntax {
    keywords: &[
        "if", "then", "else", "fi", "for", "do", "done", "while", "case", "esac", "function", "export", "local",
        "return",
    ],
    line_comment: "#",
};
const PLAIN: Syntax = Syntax { keywords: &[], line_comment: "" };

fn syntax_for(ext: &str) -> &'static Syntax {
    match ext {
        "rs" => &RUST,
        "py" => &PYTHON,
        "sh" | "bash" | "zsh" | "yaml" | "yml" | "toml" | "rb" => &SHELL,
        "js" | "jsx" | "ts" | "tsx" | "go" | "java" | "c" | "h" | "cpp" | "hpp" | "cs" | "php" | "swift" | "kt" => {
            &C_LIKE
        }
        _ => &PLAIN,
    }
}

/// Appends one highlighted line (without newline) to `out`.
pub fn highlight_line(line: &str, ext: &str, out: &mut String) {
    let syn = syntax_for(ext);
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let rest = &line[i..];
        if !syn.line_comment.is_empty() && rest.starts_with(syn.line_comment) {
            out.push_str(COMMENT);
            out.push_str(rest);
            out.push_str(RESET);
            return;
        }
        match b[i] {
            q @ (b'"' | b'\'') => {
                let mut j = i + 1;
                while j < b.len() && b[j] != q {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                let end = (j + 1).min(b.len());
                out.push_str(STRING);
                out.push_str(&line[i..end]);
                out.push_str(RESET);
                i = end;
            }
            c if c.is_ascii_digit() => {
                let end =
                    i + b[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'.' || **c == b'_').count();
                out.push_str(NUMBER);
                out.push_str(&line[i..end]);
                out.push_str(RESET);
                i = end;
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let end = i + b[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
                let word = &line[i..end];
                if syn.keywords.contains(&word) {
                    out.push_str(KEYWORD);
                    out.push_str(word);
                    out.push_str(RESET);
                } else {
                    out.push_str(word);
                }
                i = end;
            }
            _ => {
                // copy one full UTF-8 character
                let len = line[i..].chars().next().map_or(1, char::len_utf8);
                out.push_str(&line[i..i + len]);
                i += len;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hl(l: &str, ext: &str) -> String {
        let mut s = String::new();
        highlight_line(l, ext, &mut s);
        s
    }

    #[test]
    fn colors_keywords_strings_comments() {
        let s = hl("fn main() { // hi", "rs");
        assert!(s.contains("\x1b[35mfn\x1b[0m") && s.contains("\x1b[90m// hi\x1b[0m"));
        assert!(hl("x = \"a b\"", "py").contains("\x1b[32m\"a b\"\x1b[0m"));
    }

    #[test]
    fn plain_text_and_utf8_are_intact() {
        assert_eq!(hl("héllo wörld", "txt"), "héllo wörld");
        let s = hl("let s = \"unterminated", "rs");
        assert!(s.ends_with("\x1b[0m"));
    }
}
