//! Lightweight patterns for `--include` / `--exclude` / `--skeleton-scope`.
//!
//! * `*.rs`, `main-*`, `*test*`  - glob against the file name
//! * `src/**/mod.rs`, `docs/*`   - pattern containing `/` is matched against the whole relative path
//! * `/docs`, `docs/`            - matches any directory component named like that (0.1.x compatible)
//!
//! `*` matches any run of characters (including `/`), `?` matches one byte.

/// Iterative glob matcher (`*`, `?`), O(n*m) worst case, no allocations.
pub fn glob_match(pat: &str, text: &str) -> bool {
    let (p, t) = (pat.as_bytes(), text.as_bytes());
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

#[derive(Debug, Clone)]
enum Pattern {
    DirComponent(Box<str>),
    FullPath(Box<str>),
    FileName(Box<str>),
}

#[derive(Debug, Clone, Default)]
pub struct PatternSet {
    patterns: Vec<Pattern>,
}

impl PatternSet {
    pub fn new<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut patterns = Vec::new();
        for item in items {
            let raw = item.as_ref().trim().trim_matches(['"', '\'']);
            if raw.is_empty() {
                continue;
            }
            let p = if let Some(rest) = raw.strip_prefix('/') {
                if rest.is_empty() {
                    continue;
                }
                Pattern::DirComponent(rest.trim_end_matches('/').into())
            } else if let Some(rest) = raw.strip_suffix('/') {
                Pattern::DirComponent(rest.into())
            } else if raw.contains('/') {
                Pattern::FullPath(raw.into())
            } else {
                Pattern::FileName(raw.into())
            };
            patterns.push(p);
        }
        Self { patterns }
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    pub fn matches(&self, rel: &str) -> bool {
        self.patterns.iter().any(|p| match p {
            Pattern::FileName(g) => {
                let name = rel.rsplit('/').next().unwrap_or(rel);
                glob_match(g, name)
            }
            Pattern::FullPath(g) => glob_match(g, rel),
            Pattern::DirComponent(g) => rel.split('/').any(|c| glob_match(g, c)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob() {
        assert!(glob_match("*.rs", "main.rs"));
        assert!(!glob_match("*.rs", "main.rsx"));
        assert!(glob_match("main-*", "main-test.js"));
        assert!(glob_match("*n_*", "utils_n_helper.rs"));
        assert!(glob_match("a?c", "abc"));
        assert!(!glob_match("a?c", "ac"));
        assert!(glob_match("*", ""));
        assert!(glob_match("a*b*c", "aXXbYYc"));
        assert!(!glob_match("a*b*c", "aXXbYY"));
    }

    #[test]
    fn compat_0_1_cases() {
        let set = |p: &str| PatternSet::new([p]);
        assert!(set("*.rs").matches("src/main.rs"));
        assert!(!set("*.js").matches("src/main.rs"));
        assert!(set("main-*").matches("src/main-test.js"));
        assert!(set("*n_*").matches("src/utils_n_helper.rs"));
        assert!(set("main.js").matches("main.js"));
        assert!(set("/docs").matches("docs/index.md"));
        assert!(set("/st*").matches("src/styles/main.css"));
        assert!(set("/*init*").matches("src/init_db/main.rs"));
        assert!(!set("/docs").matches("src/main.rs"));
    }

    #[test]
    fn full_path_and_dir_suffix() {
        let set = |p: &str| PatternSet::new([p]);
        assert!(set("src/*/mod.rs").matches("src/tree/mod.rs"));
        assert!(!set("src/*/mod.rs").matches("tests/tree/mod.rs"));
        assert!(set("docs/").matches("a/docs/x.md"));
        assert!(PatternSet::new(["", "  "]).is_empty());
    }
}
