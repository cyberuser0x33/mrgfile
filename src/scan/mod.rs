//! Filesystem scanning: ignore rules, parallel walk, binary detection, patterns.

pub mod binary;
pub mod filter;
pub mod patterns;
pub mod secrets;
pub mod walker;

/// Reasons a file is not merged (for `--debug` output and statistics).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkipReason {
    Binary,
    Ignored,
    Size,
    NotIncluded,
    Excluded,
    NonUtf8Name,
}

impl SkipReason {
    pub const ALL: [SkipReason; 6] = [
        SkipReason::Binary,
        SkipReason::Ignored,
        SkipReason::Size,
        SkipReason::NotIncluded,
        SkipReason::Excluded,
        SkipReason::NonUtf8Name,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Ignored => "ignored",
            Self::Size => "size",
            Self::NotIncluded => "not-included",
            Self::Excluded => "excluded",
            Self::NonUtf8Name => "non-utf8-name",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|r| *r == self).unwrap_or(0)
    }
}

/// Counters always on; per-file lines only when `--debug` is set.
#[derive(Debug, Default)]
pub struct Diagnostics {
    pub counts: [usize; 6],
    pub lines: Vec<String>,
    pub debug: bool,
}

impl Diagnostics {
    pub fn new(debug: bool) -> Self {
        Self { debug, ..Default::default() }
    }

    pub fn skip(&mut self, reason: SkipReason, rel: &str, detail: impl FnOnce() -> String) {
        self.counts[reason.index()] += 1;
        if self.debug {
            self.lines.push(format!("skip {}: {} ({})", reason.label(), rel, detail()));
        }
    }

    pub fn count(&self, reason: SkipReason) -> usize {
        self.counts[reason.index()]
    }
}
