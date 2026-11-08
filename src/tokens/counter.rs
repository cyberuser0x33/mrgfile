//! Token counting behind a small trait (the rest of the program never sees `tokenizers`).

use super::manifest::Entry;
use crate::error::{MrgError, Result};
use smallvec::SmallVec;
use std::path::Path;
use tokenizers::Tokenizer;

/// Chunk size for very large inputs (keeps tokenizer memory bounded).
const CHUNK: usize = 1024 * 1024;

pub trait TokenCounter: Send + Sync {
    fn label(&self) -> &str;
    fn count(&self, text: &str) -> usize;
}

pub struct HfCounter {
    tok: Tokenizer,
    label: String,
}

impl HfCounter {
    pub fn load(entry: &Entry, path: &Path) -> Result<Self> {
        let tok = Tokenizer::from_file(path).map_err(|e| {
            // A truncated/corrupted cache file must not poison later runs.
            let _ = std::fs::remove_file(path);
            MrgError::Tokenizer(format!("{}: {e} (cache file removed, run again to re-download)", entry.id))
        })?;
        Ok(Self { tok, label: entry.label() })
    }

    #[inline]
    fn encode_len(&self, text: &str) -> usize {
        // add_special_tokens = false: BOS/EOS are not part of the *content* (0.1.x inflated counts).
        self.tok.encode_fast(text, false).map(|e| e.get_ids().len()).unwrap_or(0)
    }
}

impl TokenCounter for HfCounter {
    fn label(&self) -> &str {
        &self.label
    }

    fn count(&self, text: &str) -> usize {
        if text.len() <= CHUNK {
            return self.encode_len(text);
        }
        let mut total = 0;
        let mut rest = text;
        while !rest.is_empty() {
            let mut end = rest.len().min(CHUNK);
            if end < rest.len() {
                if let Some(nl) = memchr::memrchr(b'\n', &rest.as_bytes()[..end]) {
                    if nl > 0 {
                        end = nl + 1;
                    }
                }
                while !rest.is_char_boundary(end) {
                    end -= 1;
                }
            }
            total += self.encode_len(&rest[..end]);
            rest = &rest[end..];
        }
        total
    }
}

pub type Counts = SmallVec<[usize; 4]>;

#[derive(Default)]
pub struct CounterSet {
    counters: Vec<Box<dyn TokenCounter>>,
}

impl CounterSet {
    pub fn new(counters: Vec<Box<dyn TokenCounter>>) -> Self {
        Self { counters }
    }

    pub fn len(&self) -> usize {
        self.counters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.counters.is_empty()
    }

    pub fn labels(&self) -> Vec<&str> {
        self.counters.iter().map(|c| c.label()).collect()
    }

    /// Counts `text` with the tokenizer at `index`.
    pub fn count_all_one(&self, index: usize, text: &str) -> usize {
        self.counters[index].count(text)
    }

    /// Counts `text` with every tokenizer (order = construction order).
    pub fn count_all(&self, text: &str) -> Counts {
        self.counters.iter().map(|c| c.count(text)).collect()
    }
}

#[cfg(test)]
pub struct FixedCounter(pub usize);

#[cfg(test)]
impl TokenCounter for FixedCounter {
    fn label(&self) -> &str {
        "fixed"
    }
    fn count(&self, text: &str) -> usize {
        text.len() / self.0.max(1)
    }
}
