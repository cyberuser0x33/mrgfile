//! The single place that decides how a file (and the tree) is serialised.
//! The very same bytes are counted by the tokenizers and written to disk,
//! so statistics always match the produced file.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `` `path`: `` + fenced code block (default; fence grows when content contains backticks).
    Md,
    /// `<file path="..."> ... </file>`
    Xml,
    /// `=== start path === ... === end path ===` (0.1.x style)
    Plain,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Md => "md",
            Self::Xml => "xml",
            Self::Plain => "plain",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "md" => Some(Self::Md),
            "xml" => Some(Self::Xml),
            "plain" => Some(Self::Plain),
            _ => None,
        }
    }

    /// Recognises the layout from the body itself (the header no longer stores it):
    /// the format whose first file block starts earliest wins; `Md` when nothing matches.
    pub fn detect(body: &str) -> Self {
        [Self::Md, Self::Xml, Self::Plain]
            .into_iter()
            .filter_map(|f| locate_files(body, f).map(|i| (i, f)))
            .min_by_key(|(i, _)| *i)
            .map_or(Self::Md, |(_, f)| f)
    }
}

/// Length of the longest run of consecutive backticks.
fn longest_backtick_run(s: &str) -> usize {
    let (mut best, mut cur) = (0usize, 0usize);
    for &b in s.as_bytes() {
        if b == b'`' {
            cur += 1;
            best = best.max(cur);
        } else {
            cur = 0;
        }
    }
    best
}

fn push_attr_escaped(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            _ => out.push(c),
        }
    }
}

/// Appends one file block to `out`.
pub fn write_block(fmt: Format, rel: &str, content: &str, out: &mut String) {
    let needs_nl = !content.is_empty() && !content.ends_with('\n');
    match fmt {
        Format::Md => {
            let fence_len = (longest_backtick_run(content) + 1).max(3);
            out.reserve(content.len() + rel.len() + 2 * fence_len + 16);
            out.push('`');
            out.push_str(rel);
            out.push_str("`:\n\n");
            for _ in 0..fence_len {
                out.push('`');
            }
            out.push_str(crate::util::extension(rel));
            out.push('\n');
            out.push_str(content);
            if needs_nl {
                out.push('\n');
            }
            for _ in 0..fence_len {
                out.push('`');
            }
            out.push_str("\n\n");
        }
        Format::Xml => {
            let mut tag = String::from("file");
            while content.contains(&format!("</{tag}>")) {
                tag.push('_');
            }
            out.reserve(content.len() + rel.len() + 32);
            out.push('<');
            out.push_str(&tag);
            out.push_str(" path=\"");
            push_attr_escaped(out, rel);
            out.push_str("\">\n");
            out.push_str(content);
            if needs_nl {
                out.push('\n');
            }
            out.push_str("</");
            out.push_str(&tag);
            out.push_str(">\n");
        }
        Format::Plain => {
            out.reserve(content.len() + rel.len() * 2 + 32);
            out.push_str("=== start ");
            out.push_str(rel);
            out.push_str(" ===\n");
            out.push_str(content);
            if needs_nl || content.is_empty() {
                out.push('\n');
            }
            out.push_str("=== end ");
            out.push_str(rel);
            out.push_str(" ===\n\n");
        }
    }
}

/// Tree section written at the beginning of the body.
pub fn write_tree_section(style_name: &str, tree: &str, note: Option<&str>, out: &mut String) {
    out.push_str("Project Structure (");
    out.push_str(style_name);
    out.push_str("):\n");
    if let Some(n) = note {
        out.push_str(n);
        out.push('\n');
    }
    out.push_str(tree);
    if !tree.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
}

/// Byte offset where the file blocks start inside a body (0 when there is no tree).
pub fn locate_files(body: &str, fmt: Format) -> Option<usize> {
    let (head, inner) = match fmt {
        Format::Md => ("`", "\n\n`"),
        Format::Xml => ("<file", "\n<file"),
        Format::Plain => ("=== start ", "\n=== start "),
    };
    if body.starts_with(head) {
        return Some(0);
    }
    let skip = if fmt == Format::Md { 2 } else { 1 };
    body.find(inner).map(|i| i + skip)
}

/// Splits a body into `(tree_section, files)`.
pub fn split_body(body: &str, fmt: Format) -> (&str, &str) {
    match locate_files(body, fmt) {
        Some(i) => (body[..i].trim_end(), &body[i..]),
        None => (body.trim_end(), ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(fmt: Format, rel: &str, content: &str) -> String {
        let mut s = String::new();
        write_block(fmt, rel, content, &mut s);
        s
    }

    #[test]
    fn md_basic() {
        assert_eq!(
            block(Format::Md, "src/main.rs", "fn main() {}\n"),
            "`src/main.rs`:\n\n```rs\nfn main() {}\n```\n\n"
        );
        assert_eq!(block(Format::Md, "LICENSE", "x"), "`LICENSE`:\n\n```\nx\n```\n\n");
    }

    #[test]
    fn md_fence_grows_with_content() {
        let b = block(Format::Md, "a.md", "text\n```rs\ncode\n```\n");
        assert!(b.contains("\n````md\n"), "{b}");
        assert!(b.ends_with("\n````\n\n"));
        let b = block(Format::Md, "a.md", "`````five\n");
        assert!(b.contains("\n``````md\n"));
    }

    #[test]
    fn xml_and_plain() {
        assert_eq!(block(Format::Xml, "a&b.txt", "hi"), "<file path=\"a&amp;b.txt\">\nhi\n</file>\n");
        let x = block(Format::Xml, "a.xml", "text </file> more\n");
        assert!(x.starts_with("<file_ path=") && x.ends_with("</file_>\n"));
        assert_eq!(block(Format::Plain, "a.txt", "hi\n"), "=== start a.txt ===\nhi\n=== end a.txt ===\n\n");
    }

    #[test]
    fn detect_from_body() {
        for fmt in [Format::Md, Format::Xml, Format::Plain] {
            let mut tree = String::new();
            write_tree_section("compact", "./: a.rs\n", None, &mut tree);
            let mut files = String::new();
            write_block(fmt, "a.rs", "fn a() {}\n", &mut files);
            assert_eq!(Format::detect(&format!("{tree}{files}")), fmt, "with tree");
            assert_eq!(Format::detect(&files), fmt, "without tree");
        }
        assert_eq!(Format::detect(""), Format::Md);
    }

    #[test]
    fn split_body_variants() {
        let mut body = String::new();
        write_tree_section("compact", "./: a.rs\n", None, &mut body);
        write_block(Format::Md, "a.rs", "x\n", &mut body);
        let (tree, files) = split_body(&body, Format::Md);
        assert!(tree.starts_with("Project Structure (compact):"));
        assert!(files.starts_with("`a.rs`:"));

        let (t, f) = split_body("`a.rs`:\n\n```rs\nx\n```\n\n", Format::Md);
        assert_eq!(t, "");
        assert!(f.starts_with("`a.rs`"));

        let mut body = String::new();
        write_tree_section("compact", "./: a.rs\n", None, &mut body);
        write_block(Format::Xml, "a.rs", "x\n", &mut body);
        assert!(split_body(&body, Format::Xml).1.starts_with("<file"));
    }
}
