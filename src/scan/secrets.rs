//! Very small secret heuristics. Only reports *that* something looks like a secret
//! (never the value itself). Disabled with `--no-secret-scan`.

use memchr::memmem;

/// Returns a short label of the first suspicious pattern found, if any.
pub fn find_secret(text: &str) -> Option<&'static str> {
    let b = text.as_bytes();

    if let Some(i) = memmem::find(b, b"-----BEGIN ") {
        let tail = &b[i..b.len().min(i + 64)];
        if memmem::find(tail, b"PRIVATE KEY").is_some() {
            return Some("private key block");
        }
    }
    if prefixed(b, b"AKIA", 16, |c| c.is_ascii_uppercase() || c.is_ascii_digit()).is_some() {
        return Some("AWS access key id");
    }
    if prefixed(b, b"ghp_", 36, |c| c.is_ascii_alphanumeric()).is_some() {
        return Some("GitHub personal access token");
    }
    if prefixed(b, b"github_pat_", 22, |c| c.is_ascii_alphanumeric() || c == b'_').is_some() {
        return Some("GitHub fine-grained token");
    }
    for p in [&b"xoxb-"[..], b"xoxp-", b"xoxa-"] {
        if prefixed(b, p, 10, |c| c.is_ascii_alphanumeric() || c == b'-').is_some() {
            return Some("Slack token");
        }
    }
    None
}

/// Finds `prefix` followed by at least `min` bytes satisfying `ok`.
fn prefixed(hay: &[u8], prefix: &[u8], min: usize, ok: impl Fn(u8) -> bool) -> Option<()> {
    let mut start = 0;
    while let Some(off) = memmem::find(&hay[start..], prefix) {
        let at = start + off + prefix.len();
        let run = hay[at..].iter().take_while(|&&c| ok(c)).count();
        if run >= min {
            return Some(());
        }
        start = at;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects() {
        assert_eq!(find_secret("-----BEGIN RSA PRIVATE KEY-----\nabc"), Some("private key block"));
        assert_eq!(find_secret("id = AKIAABCDEFGHIJKLMNOP"), Some("AWS access key id"));
        assert_eq!(find_secret("t = ghp_abcdefghijklmnopqrstuvwxyz0123456789"), Some("GitHub personal access token"));
        assert_eq!(find_secret("fn main() { println!(\"hi\"); }"), None);
        assert_eq!(find_secret("AKIA short"), None);
    }
}
