//! Lookup over the manifest.

use super::manifest::{self, Entry, Manifest};
use crate::error::{MrgError, Result};

pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    pub fn load() -> Self {
        Self::from_manifest(manifest::load())
    }

    pub fn from_manifest(m: Manifest) -> Self {
        Self { entries: m.entries }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn defaults(&self) -> Vec<&Entry> {
        self.entries.iter().filter(|e| e.default).collect()
    }

    /// One entry per family (the last, i.e. newest, wins). Preserves manifest order otherwise.
    pub fn unique_families(&self) -> Vec<&Entry> {
        let mut out: Vec<&Entry> = Vec::new();
        for e in &self.entries {
            match out.iter_mut().find(|o| o.family == e.family) {
                Some(slot) => *slot = e,
                None => out.push(e),
            }
        }
        out
    }

    pub fn find(&self, key: &str) -> Option<&Entry> {
        let k = key.trim().to_ascii_lowercase();
        self.entries.iter().find(|e| {
            e.id.eq_ignore_ascii_case(&k)
                || e.display.eq_ignore_ascii_case(&k)
                || e.aliases.iter().any(|a| a.eq_ignore_ascii_case(&k))
        })
    }

    /// Resolves user supplied names; empty input = defaults.
    pub fn resolve(&self, keys: &[String]) -> Result<Vec<&Entry>> {
        if keys.is_empty() {
            return Ok(self.defaults());
        }
        // `--tokenizers none`: skip token statistics entirely (offline, fastest).
        if keys.len() == 1 && keys[0].trim().eq_ignore_ascii_case("none") {
            return Ok(Vec::new());
        }
        let mut out: Vec<&Entry> = Vec::new();
        for k in keys {
            let e = self
                .find(k)
                .ok_or_else(|| MrgError::usage(format!("unknown tokenizer '{k}' (see `mrg tokenizers list`)")))?;
            if !out.iter().any(|o| o.id == e.id) {
                out.push(e);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_and_families() {
        let r = Registry::from_manifest(manifest::embedded());
        assert_eq!(r.defaults().len(), 3);
        assert_eq!(r.find("GPT-4o").unwrap().id, "gpt4o");
        assert_eq!(r.find("deepseek-r1").unwrap().id, "deepseek-v2-v3-r1");
        assert!(r.find("nope").is_none());
        assert!(r.resolve(&["nope".into()]).is_err());
        assert_eq!(r.resolve(&[]).unwrap().len(), 3);
        assert!(r.resolve(&["none".into()]).unwrap().is_empty());
        let fam = r.unique_families();
        assert_eq!(fam.iter().filter(|e| e.family == "deepseek").count(), 1);
        assert_eq!(fam.iter().find(|e| e.family == "deepseek").unwrap().id, "deepseek-3.2");
        assert_eq!(fam.len(), 14);
    }
}
