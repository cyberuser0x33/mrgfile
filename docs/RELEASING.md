# Releasing

Checklist for a new version (`X.Y.Z`).

1. **Version and notes**
   - `version = "X.Y.Z"` in `Cargo.toml`; `Cargo.lock` is committed (`cargo build` refreshes it).
   - `CHANGELOG.md`: heading `## X.Y.Z - YYYY-MM-DD`.
2. **Local checks** (the same as CI)
   ```sh
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test --all-targets
   cargo build --release --no-default-features --features lang-rust   # minimal build
   ```
3. **Package check**
   ```sh
   cargo package --list        # LICENSE.txt, README.md, src/**, tests/** must be there; no target/, no mrg-*.txt
   cargo publish --dry-run
   ```
4. **Smoke test the release binary** - see "Testing a release build" below.
5. **Commit, tag, push**
   ```sh
   git commit -am "Release X.Y.Z"
   git tag vX.Y.Z
   git push && git push --tags      # the Release workflow attaches binaries to a GitHub release
   ```
6. **Publish to crates.io** (needs `cargo login` once)
   ```sh
   cargo publish
   ```
   A published version cannot be changed, only yanked (`cargo yank --version X.Y.Z`).

## Testing a release build

```sh
cargo build --release
mrg=./target/release/mrg            # Windows: .\target\release\mrg.exe
$mrg --version
$mrg -m . -o /tmp/self.txt --debug  # header, compact tree, Execution-Time (green on a terminal)
$mrg verify /tmp/self.txt           # OK
$mrg -c /tmp/self.txt --all         # downloads tokenizers on the first run
$mrg -m . --mode minify -o /tmp/min.txt && $mrg -m . --mode skeleton -o /tmp/skel.txt
$mrg clone https://github.com/BurntSushi/ripgrep --out /tmp/dumps   # header has a `source:` line
```

## Notes

- `cargo install mrgfile` compiles tree-sitter grammars (C code): a C compiler is required
  (MSVC Build Tools on Windows, Xcode command line tools on macOS, `build-essential` on Linux).
  `--no-default-features --features lang-rust` makes the build lighter.
- The crate name `mrgfile` on crates.io must be owned by you (`cargo owner --list mrgfile`).
