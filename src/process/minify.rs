//! Comment/blank-line removal. tree-sitter when a grammar exists, state machine otherwise.

use super::{fallback, lang};

pub fn minify(src: &str, ext: &str, out: &mut String) {
    if let Some(l) = lang::lang_for(ext) {
        if let Some(tree) = lang::parse(&l, src) {
            let ranges = comment_ranges(&tree);
            let mut stripped = String::with_capacity(src.len());
            let mut from = 0;
            for (s, e) in ranges {
                if s < from || e > src.len() {
                    continue;
                }
                stripped.push_str(&src[from..s]);
                let prev_ws = stripped.chars().next_back().is_none_or(char::is_whitespace);
                let next_ws = src[e..].chars().next().is_none_or(char::is_whitespace);
                if !prev_ws && !next_ws {
                    stripped.push(' ');
                }
                from = e;
            }
            stripped.push_str(&src[from..]);
            fallback::normalize_lines(&stripped, out);
            return;
        }
    }
    fallback::minify(src, ext, out);
}

/// Iterative pre-order walk; comment subtrees are not descended into.
fn comment_ranges(tree: &tree_sitter::Tree) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let is_comment = node.kind().contains("comment");
        if is_comment {
            ranges.push((node.start_byte(), node.end_byte()));
        }
        if !is_comment && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return ranges;
            }
        }
    }
}
