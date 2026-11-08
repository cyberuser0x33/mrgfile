//! Tokenizer manifest, lazy downloads and counting.

pub mod counter;
pub mod download;
pub mod manifest;
pub mod registry;

use crate::error::Result;
use counter::{CounterSet, HfCounter};
use manifest::Entry;

/// Downloads every missing file (call this *outside* the timed section).
pub fn prefetch(entries: &[&Entry], offline: bool, note: &mut dyn FnMut(&str)) -> Result<()> {
    for e in entries {
        download::ensure(e, offline, note)?;
    }
    Ok(())
}

/// Loads cached tokenizers (parsing the vocab is real work, so it *is* timed).
pub fn load(entries: &[&Entry]) -> Result<CounterSet> {
    let mut v: Vec<Box<dyn counter::TokenCounter>> = Vec::with_capacity(entries.len());
    for e in entries {
        let path = download::path_for(e)?;
        v.push(Box::new(HfCounter::load(e, &path)?));
    }
    Ok(CounterSet::new(v))
}
