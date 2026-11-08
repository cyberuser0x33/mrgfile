//! Document header.
//!
//! ```text
//! mrgfile: 0.2.0
//! project: mrgfile
//! created-utc: 2026-11-04//20:02:11
//! created-local: 2026-11-04//21:02:11 +01:00
//! source: https://github.com/user/repo @ main (a1b2c3d)
//! part: 2/5
//! mode: full | files: 42
//! sha3-256: <64 hex chars>
//! #=#=#=#
//! <body>                      <- the SHA3-256 covers exactly these bytes
//! #=#=#=#
//! ```
//! `source` appears only for `mrg clone`, `part` only for split parts.

use memchr::memmem;

pub const DELIM: &[u8] = b"#=#=#=#\n";
pub const HASH_LEN: usize = 64;

#[derive(Debug, Clone)]
pub struct Header<'a> {
    pub version: &'a str,
    pub project: &'a str,
    pub created_utc: &'a str,
    pub created_local: &'a str,
    /// Already sanitised (see `git::url::sanitize_url`).
    pub source: Option<&'a str>,
    /// `(part, total)`.
    pub part: Option<(usize, usize)>,
    pub mode: &'a str,
    pub files: usize,
}

impl Header<'_> {
    /// Renders the header with `hash_hex` (use `PLACEHOLDER` first, patch later).
    pub fn render(&self, hash_hex: &str) -> String {
        let mut s = String::with_capacity(320);
        s.push_str(&format!("mrgfile: {}\n", self.version));
        s.push_str(&format!("project: {}\n", self.project));
        s.push_str(&format!("created-utc: {}\n", self.created_utc));
        s.push_str(&format!("created-local: {}\n", self.created_local));
        if let Some(src) = self.source {
            s.push_str(&format!("source: {src}\n"));
        }
        if let Some((p, n)) = self.part {
            s.push_str(&format!("part: {p}/{n}\n"));
        }
        s.push_str(&format!("mode: {} | files: {}\n", self.mode, self.files));
        s.push_str("sha3-256: ");
        s.push_str(hash_hex);
        s.push('\n');
        s
    }
}

pub const PLACEHOLDER: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Byte offset of the hash digits inside a rendered header.
pub fn hash_offset(rendered: &str) -> Option<usize> {
    rendered.rfind("sha3-256: ").map(|i| i + "sha3-256: ".len())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// Index of the first byte after the opening delimiter line.
    pub body_start: usize,
    /// Index of the closing delimiter (or `len` when missing).
    pub body_end: usize,
}

/// Finds the hashed body region inside a whole document.
pub fn locate(doc: &[u8]) -> Option<Located> {
    let first = memmem::find(doc, DELIM)?;
    let body_start = first + DELIM.len();
    let body_end = match memmem::rfind(doc, DELIM) {
        Some(last) if last >= body_start => last,
        _ => doc.len(),
    };
    Some(Located { body_start, body_end })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub fields: Vec<(String, String)>,
}

impl Parsed {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// Parses header text (everything before the opening delimiter).
pub fn parse(header: &str) -> Parsed {
    let mut fields = Vec::new();
    for line in header.lines() {
        for part in line.split(" | ") {
            if let Some((k, v)) = part.split_once(": ") {
                fields.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    Parsed { fields }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Header<'static> {
        Header {
            version: "0.2.0",
            project: "demo",
            created_utc: "2026-11-04//20:02:11",
            created_local: "2026-11-04//21:02:11 +01:00",
            source: Some("https://github.com/u/r @ main (a1b2c3d)"),
            part: None,
            mode: "full",
            files: 42,
        }
    }

    #[test]
    fn render_and_parse() {
        let h = sample().render(PLACEHOLDER);
        let off = hash_offset(&h).unwrap();
        assert_eq!(&h[off..off + HASH_LEN], PLACEHOLDER);
        assert!(h.ends_with('\n'));
        let p = parse(&h);
        assert_eq!(p.get("project"), Some("demo"));
        assert_eq!(p.get("files"), Some("42"));
        assert_eq!(p.get("mrgfile"), Some("0.2.0"));
        assert_eq!(p.get("mode"), Some("full"));
        assert!(!h.contains("format:") && !h.contains("tree:") && !h.contains("content:"));
        assert_eq!(p.get("source"), Some("https://github.com/u/r @ main (a1b2c3d)"));
        assert_eq!(p.get("created-utc"), Some("2026-11-04//20:02:11"));
        assert_eq!(p.get("created-local"), Some("2026-11-04//21:02:11 +01:00"));
    }

    #[test]
    fn optional_lines() {
        let mut h = sample();
        h.source = None;
        h.part = Some((2, 5));
        let r = h.render(PLACEHOLDER);
        assert!(!r.contains("source:"));
        assert!(r.contains("part: 2/5\n"));
    }

    #[test]
    fn locate_body() {
        let doc = b"hdr: x\n#=#=#=#\nBODY\nmore\n#=#=#=#\n";
        let l = locate(doc).unwrap();
        assert_eq!(&doc[l.body_start..l.body_end], b"BODY\nmore\n");
        assert!(locate(b"no delimiters").is_none());
    }
}
