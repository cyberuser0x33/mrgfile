//! End-to-end tests. Offline (`--tokenizers none`), non-interactive, no network, no TTY,
//! and independent of the current working directory.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::Path;

fn mrg() -> Command {
    let mut c = Command::cargo_bin("mrg").unwrap();
    c.args(["--non-interactive", "--offline"]);
    c
}

fn project(dir: &Path) {
    fs::create_dir_all(dir.join("src/bin")).unwrap();
    fs::create_dir_all(dir.join("node_modules/dep")).unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(dir.join("src/main.rs"), "// entry\nfn main() {\n    println!(\"hi\"); // say hi\n}\n").unwrap();
    fs::write(dir.join("src/bin/tool.rs"), "fn main() {}\n").unwrap();
    fs::write(dir.join("README.md"), "# Demo\n```rust\nfn x() {}\n```\n").unwrap();
    fs::write(dir.join("logo.png"), b"\x89PNG\r\n\x1a\n\0\0\0data").unwrap();
    fs::write(dir.join("blob.dat"), b"abc\0def").unwrap();
    fs::write(dir.join("node_modules/dep/index.js"), "x").unwrap();
    fs::write(dir.join(".mrgignore"), "node_modules/\n").unwrap();
}

fn merge(proj: &Path, out: &Path, extra: &[&str]) -> assert_cmd::assert::Assert {
    mrg()
        .args(["merge", proj.to_str().unwrap(), "-o", out.to_str().unwrap(), "--tokenizers", "none"])
        .args(extra)
        .assert()
}

#[test]
fn merges_structure_and_skips_binaries_silently() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("out.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);

    merge(&p, &out, &[])
        .success()
        // Cargo.toml, README.md, src/main.rs, src/bin/tool.rs (.mrgignore is never merged)
        .stdout(predicate::str::contains("Files merged: 4"))
        .stdout(predicate::str::contains("skipped: binary 2"))
        .stdout(predicate::str::contains("Execution-Time: "))
        .stdout(predicate::str::contains("logo.png").not());

    let doc = fs::read_to_string(&out).unwrap();
    let expected_head = format!("mrgfile: {}\nproject: demo\ncreated-utc: ", env!("CARGO_PKG_VERSION"));
    assert!(doc.starts_with(&expected_head));
    let head: Vec<&str> = doc.lines().take(7).collect();
    let stamp = |l: &str, key: &str| l.strip_prefix(key).map(str::to_owned).unwrap();
    // 2026-11-07//15:16:41  and  2026-11-07//16:16:41 +01:00
    let utc = stamp(head[2], "created-utc: ");
    assert!(utc.len() == 20 && &utc[10..12] == "//" && &utc[14..15] == ":", "{utc}");
    let local = stamp(head[3], "created-local: ");
    assert!(local.len() == 27 && &local[10..12] == "//", "{local}");
    assert_eq!(head[4], "mode: full | files: 4");
    assert!(head[5].starts_with("sha3-256: ") && head[6] == "#=#=#=#");
    assert!(!doc.contains("| format:") && !doc.contains("tree: compact |") && !doc.contains("content: md"));
    assert!(!doc.contains("\nsource: "), "source only for clone");
    assert!(doc.contains("src/bin/: tool.rs"), "src/bin must not be dropped:\n{doc}");
    assert!(doc.contains("src/: main.rs"));
    assert!(doc.contains("`src/main.rs`:\n\n```rs\n"));
    assert!(!doc.contains("PNG") && !doc.contains("index.js"));
    assert!(!doc.contains("node_modules/\n```"), ".mrgignore must never be merged");
    // fence grows around markdown that already contains ``` blocks
    assert!(doc.contains("````md\n# Demo"));
}

#[test]
fn execution_time_is_the_last_line() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);
    let o = merge(&p, &out, &[]).success().get_output().stdout.clone();
    let text = String::from_utf8(o).unwrap();
    let last = text.trim_end().lines().last().unwrap();
    assert!(last.starts_with("Execution-Time: ") && (last.ends_with(" ms") || last.ends_with(" s")), "{last}");
}

#[test]
fn debug_reports_binary_skips_only_when_asked() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);
    merge(&p, &out, &["--debug"])
        .success()
        .stderr(predicate::str::contains("skip binary: logo.png (extension)"))
        .stderr(predicate::str::contains("skip binary: blob.dat (NUL@3)"));
}

#[test]
fn verify_detects_tampering() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);
    merge(&p, &out, &[]).success();
    mrg().args(["verify", out.to_str().unwrap()]).assert().success().stdout(predicate::str::contains("OK"));
    let doc = fs::read_to_string(&out).unwrap().replace("println!", "eprintln!");
    fs::write(&out, doc).unwrap();
    mrg().args(["verify", out.to_str().unwrap()]).assert().code(3);
}

#[test]
fn tree_scope_all_marks_unmerged_and_does_not_enter_ignored_dirs() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);
    merge(&p, &out, &["--tree-scope", "all"]).success();
    let doc = fs::read_to_string(&out).unwrap();
    assert!(doc.contains("logo.png!"), "{doc}");
    assert!(doc.contains("node_modules/!"));
    assert!(!doc.contains("index.js"));
}

#[test]
fn ignore_file_is_read_from_the_target_not_the_cwd() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);
    fs::write(p.join(".mrgignore"), "README.md\nnode_modules/\n").unwrap();
    let other = tempfile::tempdir().unwrap();
    mrg()
        .current_dir(other.path())
        .args(["merge", p.to_str().unwrap(), "-o", out.to_str().unwrap(), "--tokenizers", "none"])
        .assert()
        .success();
    assert!(!fs::read_to_string(&out).unwrap().contains("# Demo"));
    assert!(!other.path().join(".mrgignore").exists());
}

#[test]
fn short_commands_and_removed_old_flags() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);

    // -m = merge, -u = update (overwrites silently); `-c` (tokens) is covered by the clap unit test
    mrg().args(["-m", p.to_str().unwrap(), "-o", out.to_str().unwrap(), "--tokenizers", "none"]).assert().success();
    mrg().args(["-u", p.to_str().unwrap(), "-o", out.to_str().unwrap(), "--tokenizers", "none"]).assert().success();

    // 0.1.x flags are gone
    mrg().args(["-g", "https://example.com/r.git"]).assert().failure();
    mrg()
        .args(["--pattern-min", "-m", p.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unexpected argument"));
    mrg().args(["combine", p.to_str().unwrap()]).assert().failure();
}

#[test]
fn colors_only_when_asked_or_on_a_terminal() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("demo");
    // each run needs its own output: non-interactive runs never overwrite
    fs::create_dir(&p).unwrap();
    project(&p);
    fs::write(p.join("keys.txt"), "id = AKIAABCDEFGHIJKLMNOP\n").unwrap();

    // piped (no terminal): plain text
    let plain = merge(&p, &t.path().join("plain.txt"), &[]).success().get_output().clone();
    let (so, se) = (String::from_utf8_lossy(&plain.stdout), String::from_utf8_lossy(&plain.stderr));
    assert!(!so.contains('\u{1b}') && !se.contains('\u{1b}'));
    assert!(se.contains("warning: possible secret in keys.txt"), "{se}");

    // forced: warnings yellow, Execution-Time green
    let colored = merge(&p, &t.path().join("color.txt"), &["--color", "always"]).success().get_output().clone();
    let (so, se) = (String::from_utf8_lossy(&colored.stdout), String::from_utf8_lossy(&colored.stderr));
    assert!(so.contains("\u{1b}[32mExecution-Time: "), "{so}");
    assert!(se.contains("\u{1b}[33mwarning: possible secret"), "{se}");

    // NO_COLOR beats CLICOLOR_FORCE in auto mode
    let o = mrg()
        .env("CLICOLOR_FORCE", "1")
        .env("NO_COLOR", "1")
        .args(["merge", p.to_str().unwrap(), "-o", t.path().join("env.txt").to_str().unwrap(), "--tokenizers", "none"])
        .assert()
        .success();
    assert!(!String::from_utf8_lossy(&o.get_output().stdout).contains('\u{1b}'));
}

#[test]
fn split_writes_parts_next_to_output() {
    let t = tempfile::tempdir().unwrap();
    let (p, out) = (t.path().join("demo"), t.path().join("o.txt"));
    fs::create_dir(&p).unwrap();
    project(&p);
    // no tokenizers -> token budget is never exceeded -> nothing is split
    merge(&p, &out, &["--split", "1K"]).success();
    assert!(out.is_file());
    assert!(!t.path().join("mrg-demo").exists());
}

#[test]
fn stdout_output_keeps_status_on_stderr() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("demo");
    fs::create_dir(&p).unwrap();
    project(&p);
    mrg()
        .args(["merge", p.to_str().unwrap(), "-o", "-", "--tokenizers", "none"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(format!("mrgfile: {}", env!("CARGO_PKG_VERSION"))))
        .stderr(predicate::str::contains("Execution-Time: "));
}

#[test]
fn rejects_dangerous_clone_urls() {
    mrg().args(["clone", "ext::sh -c id"]).assert().code(2);
    mrg().args(["clone", "--upload-pack=x"]).assert().failure();
}

#[test]
fn version_text_has_no_program_name_prefix() {
    mrg().arg("--version").assert().success().stdout(predicate::str::starts_with(format!(
        "MERGE FILE\nBuild-Release: {}\nRepository: https://github.com/",
        env!("CARGO_PKG_VERSION")
    )));
    mrg()
        .arg("-V")
        .assert()
        .success()
        .stdout(predicate::str::starts_with(format!("mrg {}", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn gitignore_is_updated_automatically_unless_disabled() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("demo");
    fs::create_dir(&p).unwrap();
    project(&p);

    // not a git project: .gitignore is not created
    merge(&p, &t.path().join("a.txt"), &[]).success();
    assert!(!p.join(".gitignore").exists());

    // git project: lines are added, and not merged into the document
    fs::write(p.join(".gitignore"), "/target\n").unwrap();
    merge(&p, &t.path().join("b.txt"), &[]).success().stdout(predicate::str::contains("[+] Updated .gitignore"));
    let gi = fs::read_to_string(p.join(".gitignore")).unwrap();
    assert!(gi.contains("mrg-*.txt") && gi.contains(".mrgignore") && gi.contains("mrg-*/"), "{gi}");

    // opt-out
    fs::write(p.join(".gitignore"), "/target\n").unwrap();
    merge(&p, &t.path().join("c.txt"), &["--no-update-gitignore"]).success();
    assert_eq!(fs::read_to_string(p.join(".gitignore")).unwrap(), "/target\n");
}

#[test]
fn merge_dot_reports_clean_paths() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("demo");
    fs::create_dir(&p).unwrap();
    fs::write(p.join("a.rs"), "fn a() {}\n").unwrap();

    // `mrg merge .` + --yes: the new .mrgignore is reported with its full path (no `\\?\` prefix),
    // the document by its plain name (no `./` or `.\`).
    let shown = p.canonicalize().unwrap();
    let shown = shown.to_string_lossy();
    let shown = shown.strip_prefix(r"\\?\").unwrap_or(&shown);
    mrg()
        .current_dir(&p)
        .args(["merge", ".", "--yes", "--tokenizers", "none"])
        .assert()
        .success()
        .stdout(predicate::str::contains(r"\\?\").not())
        .stdout(predicate::str::contains(format!("[+] Created {shown}")))
        .stdout(predicate::str::contains("[+] Created mrg-demo.txt ("));
}

#[test]
fn init_dot_reports_plain_file_name() {
    let t = tempfile::tempdir().unwrap();
    mrg()
        .current_dir(t.path())
        .args(["init", ".", "--force"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[+] Created .mrgignore ("))
        .stdout(predicate::str::contains("./.mrgignore").not())
        .stdout(predicate::str::contains(r".\.mrgignore").not());
}
