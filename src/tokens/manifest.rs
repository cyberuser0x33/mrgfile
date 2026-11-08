//! Tokenizer manifest (embedded JSON, overridable from the user data dir).

use crate::config::settings;
use serde::Deserialize;

const EMBEDDED: &str = include_str!("manifest.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub display: String,
    /// Entries of one family produce identical counts; `--all` loads one per family.
    pub family: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub file: String,
    pub url: String,
    /// Optional lowercase hex SHA-256 of the file (absent = not verified).
    #[serde(default)]
    pub sha256: Option<String>,
    /// Counts are an approximation (no official offline tokenizer exists).
    #[serde(default)]
    pub approx: bool,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    /// Date the entry was last audited against its source.
    #[serde(default)]
    pub verified: Option<String>,
}

impl Entry {
    /// Name used in statistics (`~` marks approximations).
    pub fn label(&self) -> String {
        if self.approx { format!("{} (approx)", self.display) } else { self.display.clone() }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub entries: Vec<Entry>,
}

pub fn embedded() -> Manifest {
    serde_json::from_str(EMBEDDED).expect("embedded tokenizer manifest is valid JSON")
}

/// User override first, embedded manifest otherwise (a broken override is ignored).
pub fn load() -> Manifest {
    if let Some(p) = settings::user_manifest_path() {
        if let Ok(text) = std::fs::read_to_string(p) {
            if let Ok(m) = serde_json::from_str::<Manifest>(&text) {
                if m.schema == 1 && !m.entries.is_empty() {
                    return m;
                }
            }
        }
    }
    embedded()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_is_valid() {
        let m = embedded();
        assert_eq!(m.schema, 1);
        assert_eq!(m.entries.len(), 16);
        assert_eq!(m.entries.iter().filter(|e| e.default).count(), 3);
        let mut ids: Vec<_> = m.entries.iter().map(|e| e.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 16, "ids must be unique");
        for e in &m.entries {
            assert!(e.url.starts_with("https://"), "{}", e.id);
            assert!(!e.file.contains('/') && !e.file.contains(".."), "{}", e.id);
        }
    }
}
