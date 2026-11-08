//! Shallow clone. gitoxide first (feature `gix-clone`), system `git` as a fallback.
//! History is never downloaded (`depth = 1`).

use super::url::validate_url;
use crate::error::{MrgError, Result};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct CloneOutcome {
    /// Full commit id of the checked out revision, when it could be determined.
    pub commit: Option<String>,
    /// `"gix"` or `"git"`.
    pub backend: &'static str,
}

/// Clones `url` (optionally a branch/tag/commit `rev`) into the empty directory `dest`.
pub fn clone_shallow(url: &str, rev: Option<&str>, dest: &Path, note: &mut dyn FnMut(&str)) -> Result<CloneOutcome> {
    validate_url(url).map_err(|e| MrgError::usage(e.to_string()))?;
    if let Some(r) = rev {
        if r.starts_with('-') || r.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(MrgError::usage("invalid --rev value"));
        }
    }

    #[cfg(feature = "gix-clone")]
    {
        // A full 40/64-hex commit id cannot be requested through a ref name; use `git fetch`.
        let is_commit = rev.is_some_and(|r| r.len() >= 40 && r.bytes().all(|b| b.is_ascii_hexdigit()));
        if !is_commit {
            match gix_clone(url, rev, dest) {
                Ok(commit) => return Ok(CloneOutcome { commit, backend: "gix" }),
                Err(e) => {
                    note(&format!("gix clone failed ({e}); falling back to system git"));
                    clear_dir(dest)?;
                }
            }
        }
    }
    let _ = &note;
    git_cli_clone(url, rev, dest)
}

fn clear_dir(dest: &Path) -> Result<()> {
    if dest.exists() {
        for entry in std::fs::read_dir(dest)? {
            let p = entry?.path();
            if p.is_dir() {
                std::fs::remove_dir_all(&p)?;
            } else {
                std::fs::remove_file(&p)?;
            }
        }
    }
    Ok(())
}

#[cfg(feature = "gix-clone")]
fn gix_clone(url: &str, rev: Option<&str>, dest: &Path) -> std::result::Result<Option<String>, String> {
    use std::num::NonZeroU32;
    use std::sync::atomic::AtomicBool;

    let interrupt = AtomicBool::new(false);
    let mut prep = gix::prepare_clone(url, dest).map_err(|e| e.to_string())?;
    prep = prep.with_shallow(gix::remote::fetch::Shallow::DepthAtRemote(NonZeroU32::new(1).expect("1 is non-zero")));
    if let Some(r) = rev {
        prep = prep.with_ref_name(Some(r)).map_err(|e| e.to_string())?;
    }
    let (mut checkout, _) = prep.fetch_then_checkout(gix::progress::Discard, &interrupt).map_err(|e| e.to_string())?;
    let (repo, _) = checkout.main_worktree(gix::progress::Discard, &interrupt).map_err(|e| e.to_string())?;
    Ok(repo.head_id().ok().map(|id| id.to_string()))
}

fn git(dest: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(dest)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "protocol.ext.allow=never", "-c", "protocol.fd.allow=never"])
        .args(args)
        .output()
        .map_err(|e| {
            MrgError::Git(format!("cannot run `git`: {e} (install git or build with the gix-clone feature)"))
        })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(MrgError::Git(err.trim().lines().last().unwrap_or("git failed").to_string()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `git init` + `fetch --depth 1` + `checkout FETCH_HEAD`: one code path for branch, tag or commit.
fn git_cli_clone(url: &str, rev: Option<&str>, dest: &Path) -> Result<CloneOutcome> {
    git(dest, &["init", "-q"])?;
    git(dest, &["remote", "add", "origin", url])?;
    git(dest, &["fetch", "-q", "--depth", "1", "--no-tags", "origin", rev.unwrap_or("HEAD")])?;
    git(dest, &["checkout", "-q", "FETCH_HEAD"])?;
    let commit = git(dest, &["rev-parse", "HEAD"]).ok();
    Ok(CloneOutcome { commit, backend: "git" })
}
