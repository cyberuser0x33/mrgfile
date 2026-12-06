//! `mrg setup-icons`: never touches anything without consent, appends once, removes cleanly.
//! Always uses `--profile` with a temporary file, so the real PowerShell profile is never involved.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

fn mrg() -> Command {
    let mut c = Command::cargo_bin("mrg").unwrap();
    c.args(["--non-interactive", "--offline"]);
    // The one-time tip must never appear in tests.
    c.env("MRG_NO_HINTS", "1");
    c
}

const GLYPH: &str = "nf-md-alpha_m_circle_outline";

#[test]
fn dry_run_shows_the_block_and_writes_nothing() {
    let t = tempfile::tempdir().unwrap();
    let profile = t.path().join("profile.ps1");
    mrg()
        .args(["setup-icons", "--dry-run", "--profile", profile.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(GLYPH))
        .stdout(predicate::str::contains("nothing written"));
    assert!(!profile.exists());
}

#[test]
fn without_a_terminal_and_without_yes_nothing_changes() {
    let t = tempfile::tempdir().unwrap();
    let profile = t.path().join("profile.ps1");
    fs::write(&profile, "Import-Module Terminal-Icons\n").unwrap();
    mrg()
        .args(["setup-icons", "--profile", profile.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing changed"));
    assert_eq!(fs::read_to_string(&profile).unwrap(), "Import-Module Terminal-Icons\n");
}

#[test]
fn adds_once_and_removes_cleanly() {
    let t = tempfile::tempdir().unwrap();
    let profile = t.path().join("profile.ps1");
    let p = profile.to_str().unwrap();
    let original = "Import-Module Terminal-Icons\n";
    fs::write(&profile, original).unwrap();

    mrg().args(["--yes", "setup-icons", "--profile", p]).assert().success();
    let added = fs::read_to_string(&profile).unwrap();
    assert!(added.starts_with(original), "{added}");
    assert!(added.contains(GLYPH) && added.contains("-FileName '.mrgignore'"), "{added}");
    assert_eq!(added.matches("# >>> mrg icons").count(), 1);

    // second run: already there, file unchanged
    mrg().args(["--yes", "setup-icons", "--profile", p]).assert().success().stdout(predicate::str::contains("already"));
    assert_eq!(fs::read_to_string(&profile).unwrap(), added);

    // remove: back to the original, backup kept
    mrg().args(["--yes", "setup-icons", "--remove", "--profile", p]).assert().success();
    assert_eq!(fs::read_to_string(&profile).unwrap(), original);
    assert_eq!(fs::read_to_string(t.path().join("profile.ps1.mrg-bak")).unwrap(), added);
}

#[test]
fn creates_a_missing_profile_and_its_directory() {
    let t = tempfile::tempdir().unwrap();
    let profile = t.path().join("nested").join("profile.ps1");
    mrg().args(["--yes", "setup-icons", "--profile", profile.to_str().unwrap()]).assert().success();
    assert!(fs::read_to_string(&profile).unwrap().contains(GLYPH));
}
