//! Repository URL validation, sanitising and name extraction (pure string logic).

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlError(pub String);

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UrlError {}

const ALLOWED_SCHEMES: &[&str] = &["https", "http", "ssh", "git", "file"];

/// Rejects anything that could be interpreted as an option or an unsafe transport
/// (`ext::`, `fd::`, `--upload-pack=...`, unknown schemes).
pub fn validate_url(url: &str) -> Result<(), UrlError> {
    let u = url.trim();
    if u.is_empty() {
        return Err(UrlError("empty repository URL".into()));
    }
    if u.starts_with('-') {
        return Err(UrlError("repository URL must not start with '-'".into()));
    }
    if u.chars().any(|c| c.is_control() || c == '\0') {
        return Err(UrlError("repository URL contains control characters".into()));
    }
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("ext::") || lower.starts_with("fd::") || lower.contains("::") && !lower.contains("://") {
        return Err(UrlError("remote-helper transports (ext::, fd::, ...) are not allowed".into()));
    }
    if let Some((scheme, _)) = u.split_once("://") {
        if !ALLOWED_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()) {
            return Err(UrlError(format!("unsupported URL scheme '{scheme}'")));
        }
        return Ok(());
    }
    // scp-like: [user@]host:path
    if let Some((host, path)) = u.split_once(':')
        && !host.is_empty()
        && !path.is_empty()
        && !host.contains('/')
    {
        return Ok(());
    }
    // plain local path
    Ok(())
}

/// Removes credentials (`user:token@`) from scheme URLs so they never reach the header.
pub fn sanitize_url(url: &str) -> String {
    let u = url.trim();
    if let Some((scheme, rest)) = u.split_once("://") {
        let (authority, tail) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        return format!("{scheme}://{host}{tail}");
    }
    u.to_string()
}

/// `https://host/user/repo.git` / `git@host:user/repo.git` -> `repo`.
pub fn project_name(url: &str) -> String {
    let t = url.trim().trim_end_matches('/');
    let t = t.strip_suffix(".git").unwrap_or(t);
    let last = t.rsplit(['/', ':']).next().unwrap_or(t);
    if last.is_empty() { "project".to_string() } else { last.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation() {
        for ok in [
            "https://github.com/u/r.git",
            "http://host/r",
            "ssh://git@host/u/r.git",
            "git@github.com:u/r.git",
            "file:///tmp/repo",
            "/tmp/local/repo",
        ] {
            assert!(validate_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "--upload-pack=touch /tmp/x",
            "-oProxyCommand=evil",
            "ext::sh -c 'id'",
            "fd::3",
            "ftp://host/r",
            "https://h/\nx",
        ] {
            assert!(validate_url(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn sanitising() {
        assert_eq!(sanitize_url("https://user:tok@github.com/u/r.git"), "https://github.com/u/r.git");
        assert_eq!(sanitize_url("https://ghp_abc@github.com/u/r"), "https://github.com/u/r");
        assert_eq!(sanitize_url("https://github.com/u/r"), "https://github.com/u/r");
        assert_eq!(sanitize_url("git@github.com:u/r.git"), "git@github.com:u/r.git");
        assert_eq!(sanitize_url("https://u@h:8443/p"), "https://h:8443/p");
    }

    #[test]
    fn names() {
        assert_eq!(project_name("https://github.com/u/mrgfile.git"), "mrgfile");
        assert_eq!(project_name("https://github.com/u/mrgfile/"), "mrgfile");
        assert_eq!(project_name("git@github.com:u/repo.git"), "repo");
        assert_eq!(project_name("repo"), "repo");
    }
}
