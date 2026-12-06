# Changelog

## Unreleased
### Added
- `mrg setup-icons`: adds a Nerd Font icon (`nf-md-alpha_m_circle_outline`) for `.mrgignore` to the PowerShell profile (Terminal-Icons). It shows the exact block, asks first and only appends; without a terminal nothing changes unless `--yes` is given. `--dry-run` shows the block, `--remove` takes it out again (backup `<profile>.mrg-bak`), `--profile FILE` picks the file instead of asking `pwsh`/`powershell` for `$PROFILE`.
- A one-line tip about it is printed once per user, on stderr, after `init`/`merge`/`update`/`clone` in an interactive terminal where PowerShell is plausible. It is remembered in `<config dir>/mrgfile/icons-hint-shown`; `MRG_NO_HINTS=1`, `-q` and `--yes` silence it. Nothing is ever changed by `cargo install` itself.

## 0.2.1 - 2026-12-06
### Fixed
- Windows: paths no longer show the verbatim prefix (`\\?\E:\proj` -> `E:\proj`, `\\?\UNC\srv\share` -> `\\srv\share`). The project root is canonicalised through `util::path::canonical`, which strips the prefix only when the short form is equivalent (long paths and reserved device names keep it).
- Paths in messages are normalised on every platform: native separators, no `./` or `.\` prefix (`.\.mrgignore` -> `.mrgignore`), no duplicate or trailing separators.
### Changed
- The full path in prompts (`No .mrgignore in <dir>`, `<file> exists. Overwrite?`, `Delete <cache>?`) and in `[+] Created ...` lines is highlighted in green (`--color`, `NO_COLOR`, `CLICOLOR_FORCE` apply as before). Only the foreground color is reset, so the bold prompt text stays bold.
- Output documents on Windows are reported with `\` separators instead of `/`.

## 0.2.0 - 2026-11-08
### Breaking
- CLI redesigned around subcommands: `merge`, `clone`, `update`, `tree`, `show`, `tokens`, `verify`, `tokenizers`, `init`, `completions`. 0.1.x flags are not supported any more (see `docs/MIGRATION-0.1-to-0.2.md`). Short forms: `-m` merge, `-u` update, `-c` tokens. `-o` now means `--output` (use `--include` for the old `-o <patterns>`).
- New header: `mrgfile`, `project`, `created-utc`/`created-local` (`2026-11-07//15:16:41`), optional `source` (clone) and `part` (split), `mode | files`, `sha3-256`. Compact tree by default, adaptive code fences. `mrg verify` hashes exactly the bytes between the `#=#=#=#` delimiters.
- `--include` (old `--only`) bypasses ignore rules, as before; `--exclude` is new.
- Hidden files are no longer dropped by a blanket rule; `.mrgignore` decides (`--no-hidden` restores the old behaviour).
- Parts of a split are written next to `-o` (not into the parent of the project) and the full file is not kept.
### Removed
- All 0.1.x flags and the `[deprecated]` translation layer (`-g`, `-S`, `-f`, `-t`, `--tb`, `--pattern-*`, `--only`, `--notsplit`, `--all-structure`, `combine`, ...). See `docs/MIGRATION-0.1-to-0.2.md`.
- Dependencies: git2, reqwest, regex, hex, chrono, anyhow.
### Added
- `mrg -h` lists every flag of every command (generated from the clap definition); the examples block is gone.
- Colored output on `std` only: warnings yellow, errors red, `Execution-Time` green; `--color auto|always|never`, `NO_COLOR` respected.
- Compact tree (`--tree compact|pretty|none`, `--tree-scope included|all`, `--tree-depth`, `--count-ignored`); ignored directories are never traversed.
- `.mrgignore` template v2 with categories and 12 language presets (`mrg init --preset/--detect/--list-presets/--upgrade`); binaries are detected by the program, not by patterns.
- `--debug` (per-file skip reasons, phase timings), `--non-interactive`, `--yes`, `--offline`, `-q`.
- `Execution-Time: 12.3 s` as the last output line (prompts, clone and tokenizer downloads excluded).
- `mrg verify`, `mrg completions`, `-o -` (stdout), `--format md|xml|plain`, `--rev` for clone, secret scan warnings.
- Tokenizer manifest (lazy download, atomic, optional sha256, families, aliases, `mrg tokenizers list|update|clean`).
### Changed / fixed
- `git2` -> `gix` (shallow, depth 1) with system-`git` fallback; `reqwest` -> `ureq`; dropped `regex`, `hex`, `chrono`, `anyhow`, explicit `aws-lc-*`.
- One read per file, no whole-project content in memory, block buffers recycled, hash computed while writing, header patched in place (no second copy).
- Token counts no longer include BOS/EOS per file and are computed on the exact bytes written.
- `.mrgignore`/`.gitignore` resolved relative to the target directory, nested `.mrgignore` supported, `.gitignore` gets `.mrgignore`, `mrg-*.txt` and `mrg-*/` automatically (only for projects that already use git; `--no-update-gitignore` disables it).
- Unanchored `bin/ out/ release/ env/` removed from defaults (they hid `src/bin/`).
- TypeScript/TSX use their own grammars; tree-sitter 0.25; new grammars Java, C, C++ behind features.
- No `process::exit` in library code, no `unsafe`.
