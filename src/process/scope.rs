//! `--skeleton-scope d=src,f=main.rs`: which files get the skeleton treatment.
//! Empty scope = every file.

use crate::scan::patterns::glob_match;

#[derive(Debug, Clone, Default)]
pub struct SkeletonScope {
    dirs: Vec<Box<str>>,
    files: Vec<Box<str>>,
}

impl SkeletonScope {
    /// Accepts `d=name`, `f=name`, or a bare name (treated as directory-or-file).
    pub fn parse<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut s = Self::default();
        for it in items {
            let it = it.as_ref().trim();
            if let Some(v) = it.strip_prefix("d=") {
                s.dirs.push(v.trim().into());
            } else if let Some(v) = it.strip_prefix("f=") {
                s.files.push(v.trim().into());
            } else if !it.is_empty() {
                s.dirs.push(it.into());
                s.files.push(it.into());
            }
        }
        s
    }

    pub fn is_empty(&self) -> bool {
        self.dirs.is_empty() && self.files.is_empty()
    }

    pub fn matches(&self, rel: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        let mut parts = rel.split('/').peekable();
        while let Some(p) = parts.next() {
            let is_file = parts.peek().is_none();
            if is_file {
                if self.files.iter().any(|g| glob_match(g, p)) {
                    return true;
                }
            } else if self.dirs.iter().any(|g| glob_match(g, p)) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes() {
        assert!(SkeletonScope::parse(Vec::<&str>::new()).matches("any/file.rs"));
        let s = SkeletonScope::parse(["d=src", "f=main.rs"]);
        assert!(s.matches("src/a/b.rs"));
        assert!(s.matches("x/main.rs"));
        assert!(!s.matches("tests/a.rs"));
        let s = SkeletonScope::parse(["lib"]);
        assert!(s.matches("lib/x.py") && s.matches("lib"));
    }
}
