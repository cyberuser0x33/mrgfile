# Decisions (0.2.0)

1. **lib + thin bin.** Logic in `src/lib.rs`; `main.rs` maps errors to exit codes (`MrgError::exit_code`). `anyhow` was dropped: one typed error enum is enough and removes a dependency.
2. **No `unsafe`, no mmap.** `memmap2` needs `unsafe`; instead each file is read once into a thread-local buffer (`read_to_end`, capacity from the walker's metadata).
3. **"Zero-tick" = zero-copy / zero-cost.** `Full` mode borrows the file text (`Cow`), tree rendering works on borrowed `&str` rows, blocks are rendered into pooled `String`s, walk results are one `Box<str>` per entry. Allocations inside `tokenizers`/`tree-sitter` cannot be removed.
4. **Streaming + in-place hash.** Header is written with a 64-char placeholder, the body is hashed while written, the digits are patched with one `seek`. Output goes to a `NamedTempFile` in the destination directory and is persisted atomically. Split parts are assembled by copying byte ranges of that file.
5. **Binary detection** = extension table (no I/O) -> 8 KiB probe only for unknown extensions -> full UTF-8 validation while processing. A known-text extension that turns out to be invalid UTF-8 stays in the tree and gets a `[skipped]` block (rare; reported by `--debug`).
6. **gix with fallback.** `gix` shallow clone (depth 1); on any error or for a full commit id the system `git` (`init` + `fetch --depth 1` + `checkout FETCH_HEAD`) is used. The gix HTTP transport pulls an HTTP client; to avoid it build with `--no-default-features` (system git only). URL schemes are allow-listed (`https http ssh git file`), `ext::`/`fd::`/leading `-` rejected.
7. **Tokenizer families.** The three DeepSeek entries are one family; `--all` loads one per family. This rests on the identical counts in the 0.1.x README benchmark, not on a byte comparison of the files; verify before relying on it.
8. **Honest labels.** Claude and Gemini have no official offline tokenizer: entries are flagged `approx`.
9. **`--include` bypasses ignore rules** (compatible with 0.1.x `--only`).
10. **Tree format.** Compact, one directory per line; directories with only sub-directories get no line (chains collapse); numbered runs `{001..240}` are lossless; `*.ext×N!` groups are lossy and only used for *unmerged* files.
