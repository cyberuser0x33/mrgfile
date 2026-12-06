# mrgfile — Project Files Merger for AI Analysis 📄🚀

[![crates.io](https://img.shields.io/crates/v/mrgfile.svg)](https://crates.io/crates/mrgfile)
[![License: AGPL v3](https://img.shields.io/badge/license-AGPL--3.0-blue.svg)](https://www.gnu.org/licenses/agpl-3.0.html)

**mrgfile** is a fast Rust-powered CLI utility that merges a whole project into **one structured text document**: a short header, a token-cheap file tree and the contents of every file. The output is built for Large Language Models (GPT, Gemini, Claude, DeepSeek, ...) that you want to ask about code: analysis, refactoring, bug hunting, documentation.

> **Upgrading from 0.1.x?** The command line was redesigned and the old flags are gone. See [docs/MIGRATION-0.1-to-0.2.md](docs/MIGRATION-0.1-to-0.2.md).

---

## ✨ Features

- 🌳 **Compact project tree**: one directory per line (`src/cli/: args.rs mod.rs`), numbered ranges (`{001..240}`), markers for unmerged entries. Much cheaper in tokens than a classic `├──` tree (still available with `--tree pretty`).
- 🧮 **Token counting for 16 model entries** (GPT-4o, Gemini/Gemma, Claude, LLaMA, DeepSeek, Mistral, Phi, Cohere, GLM, Qwen, MiniMax, Kimi, ...). Vocabularies are downloaded once and cached; counts exclude special tokens and cover exactly the bytes written to the file.
- 🧬 **Processing modes**: `full` (default), `minify` (strips comments and blank noise) and `skeleton` (signatures only). Rust, Python, JavaScript/TypeScript, Go, Java, C/C++ use `tree-sitter`; other languages use a built-in fallback.
- 🪚 **Automatic splitting** into numbered parts when the token budget of the heaviest tokenizer is exceeded.
- 🛡️ **Smart ignoring**: `.mrgignore` with categories and 12 language presets, `.gitignore` support, and **binary files are detected by the program itself** (extension table, content probe, UTF-8 check), no need to list `*.png` anywhere.
- 🔑 **Secret warning**: warns (in yellow) when a file looks like it contains a private key or an AWS/GitHub/Slack token.
- 🔐 **Integrity**: SHA3-256 of the document body in the header; `mrg verify` re-checks it.
- 📥 **Remote repositories**: `mrg clone <url>` makes a shallow clone (pure-Rust `gix`, system `git` as a fallback), merges it and deletes the clone.
- 🕒 **Execution-Time** line (excludes downloads and prompts) and **colored output** (warnings yellow, errors red, time green; `NO_COLOR` respected).
- ⚡ **Fast**: one parallel pass, every file is read once, no `unsafe` code.

---

## 📥 Installation and Update

### 🦀 From [crates.io](https://crates.io/crates/mrgfile) (recommended)

```bash
cargo install mrgfile
```

### 📂 From GitHub (development version)

```bash
cargo install --git https://github.com/cyberuser0x33/mrgfile.git
```

### 🔄 Update

```bash
cargo install mrgfile --force                                           # crates.io
cargo install --git https://github.com/cyberuser0x33/mrgfile.git --force   # GitHub
```

### 🧱 Build notes

- Rust **1.88+** is required.
- The tree-sitter grammars are compiled from C, so you need a C compiler (MSVC Build Tools on Windows, Xcode command line tools on macOS, `build-essential` on Linux).
- Lighter builds: `cargo install mrgfile --no-default-features --features lang-rust` (features: `gix-clone`, `lang-rust`, `lang-python`, `lang-js`, `lang-ts`, `lang-go`, `lang-java`, `lang-c`, `mangen`). Without `gix-clone`, `mrg clone` uses the system `git`.
- Pre-built binaries for Linux, macOS and Windows are attached to the [GitHub releases](https://github.com/cyberuser0x33/mrgfile/releases).

Check the installation with `mrg --version`, and see every flag of every command with `mrg -h`.

---

## 🚀 Quick Start

```bash
mrg init --detect          # create .mrgignore for the languages found in the project
mrg -m .                   # merge the current folder  ->  ./mrg-<project>.txt
mrg -m                     # ...or pick the folder interactively
mrg tree                   # print the tree stored in the newest mrg-*.txt
mrg -c --all               # token counts of the newest mrg-*.txt for every tokenizer family
```

If the project has no `.mrgignore`, `mrg` offers to create one from the default template.

---

## 🛠️ Commands

| Command | Short | What it does |
|---|---|---|
| `mrg init [DIR]` | | Create or upgrade a `.mrgignore` (`--preset`, `--detect`, `--list-presets`, `--upgrade`, `--force`) |
| `mrg merge [DIR]` | **`-m`** | Merge a directory into one document |
| `mrg update [DIR]` | **`-u`** | Same as `merge`, but overwrites the previous output without asking |
| `mrg clone <URL>` | | Shallow-clone a repository (`--rev`, `--out`), merge it, delete the clone. Accepts every `merge` option |
| `mrg tree [FILE]` | | Show the project tree stored in a merged document (`--paths` prints one path per line) |
| `mrg show [FILE]` | | View the file contents of a merged document in a pager (`--raw` prints everything) |
| `mrg tokens [FILE]` | **`-c`** | Count tokens (`--model a,b` or `--all`); also works for any text file |
| `mrg verify <FILE>...` | | Check the SHA3-256 of the body against the header |
| `mrg tokenizers list \| update \| clean` | | Manage the tokenizer cache |
| `mrg completions <SHELL>` | | Shell completion script (bash, zsh, fish, elvish, powershell) |

`[FILE]` defaults to the newest `mrg-*.txt` in the current directory.

### ⚙️ Merge options

| Flag | Meaning |
|---|---|
| `--include PATTERNS` | Merge **only** these files (`*.rs`, `src/**/mod.rs`, `docs/`); bypasses ignore rules |
| `--exclude PATTERNS` | Drop files matching these patterns |
| `--no-gitignore`, `--no-mrgignore`, `--no-hidden` | Turn off `.gitignore` / `.mrgignore`, or skip dot-files |
| `--mode full\|minify\|skeleton\|ask` | How file contents are processed |
| `--skeleton-scope d=src,f=main.rs` | Limit `skeleton` mode to some directories or file names |
| `-s, --max-file-size SIZE` | Files above this size (`100kb`, `2mb`; default 100 KB) are "large" |
| `--large-files ask\|include\|skip` | What to do with large files (`ask` offers an interactive preview with `o`) |
| `-o, --output PATH` | Output file; `-` = stdout; a directory = default name inside it |
| `--format md\|xml\|plain` | Layout of the file blocks |
| `--split [TOKENS]` | Split into parts of at most N tokens (`500K`, `1.2M`; bare flag = `500K`); `--no-split` disables it |
| `--tree compact\|pretty\|none` | Tree layout |
| `--tree-scope included\|all` | `all` also shows ignored and binary entries, marked with `!` |
| `--tree-depth N`, `--count-ignored` | Limit the depth; count files inside ignored directories |
| `--tokenizers LIST\|none` | Tokenizers for the statistics (`none` = no statistics, no downloads) |
| `--no-update-gitignore` | Do not touch `.gitignore`. By default `.mrgignore`, `mrg-*.txt` and `mrg-*/` are added to an existing `.gitignore` (or one next to a `.git`) so they are not committed |
| `--no-secret-scan` | Do not scan for secret-looking strings |

### 🌐 Global flags

`-v/--verbose`, `--debug` (why each file was skipped + phase timings), `-q/--quiet`, `--non-interactive`, `-y/--yes`, `--offline`, `--color auto|always|never`.

Full reference: [docs/CLI.md](docs/CLI.md) · design notes: [docs/DECISIONS.md](docs/DECISIONS.md).

---

## 📝 Ignoring files

- **Binary files** (images, archives, executables, ...) are skipped automatically and silently; use `--debug` to see why a file was skipped.
- **`.mrgignore`** works like `.gitignore` and is read from the *target* directory (never from the current one). The default template is grouped in categories (secrets and credentials, VCS and OS metadata, IDE files, logs and temporary files, lock files, generated/minified files, large text dumps, boilerplate, mrgfile's own output) and `mrg init` adds language presets with build output and caches: `rust`, `python`, `node`, `go`, `jvm`, `c_cpp`, `dotnet`, `php`, `ruby`, `swift`, `dart`, `devops`.
  ```bash
  mrg init --list-presets
  mrg init --preset rust,node
  mrg init --detect        # from Cargo.toml, package.json, go.mod, ...
  mrg init --upgrade       # append patterns that newer templates have (never removes anything)
  ```
- `.mrgignore` and `.gitignore` themselves are never merged.
- Ignored directories are not even traversed, so `node_modules/` and `target/` cost nothing.
- `--include` overrides all rules for the files it names.

---

## 🎨 Icon for `.mrgignore` (PowerShell, optional)

Icons are drawn by your terminal, not by `mrg`. With [Terminal-Icons](https://github.com/devblackops/Terminal-Icons) and a Nerd Font v3:

```powershell
mrg setup-icons --dry-run   # show the block that would be appended to $PROFILE
mrg setup-icons             # ask, then append it (only appends; nothing else is touched)
mrg setup-icons --remove    # take it out again (a backup is kept)
```

`cargo install` never changes your system; the command above is the only thing that does, and only after you confirm. A one-line tip about it is shown once after your first interactive `mrg init`/`merge` (`MRG_NO_HINTS=1` turns it off).

---

## 📊 Sample Output

`mrg -m .` writes `mrg-<project>.txt`:

````text
mrgfile: 0.2.1
project: my_project
created-utc: 2026-11-08//09:15:30
created-local: 2026-11-08//10:15:30 +01:00
mode: full | files: 4
sha3-256: 8a6f3b794d...
#=#=#=#
Project Structure (compact):
./: Cargo.toml README.md
src/: lib.rs main.rs

`Cargo.toml`:

```toml
[package]
name = "my_project"
```

`src/main.rs`:

```rs
fn main() {
    println!("Hello, World!");
}
```
````

- `created-utc` and `created-local` use the form `YYYY-MM-DD//HH:MM:SS`.
- `mrg clone` adds a `source:` line (repository, revision, commit); split parts add `part: 2/5`.
- The SHA3-256 covers exactly the bytes between the two `#=#=#=#` delimiters.

The terminal prints a summary:

```text
[+] Created mrg-my_project.txt (262.15 KB)
warning: possible secret in src/scan/secrets.rs: AWS access key id
Files merged: 89
Words: 27,794 | Characters: 268,273
SHA3-256 (body): 7209b47dfe48fa0de9c17557587be258d710e0cd96627a6faae8521be0f9ba0a
Token statistics (approximate, header and tree included):
  GPT4-O1-O3-Mini: ~73,172
  Gemini-Gemma7B (approx): ~87,227
  Claude3.5-Sonnet-Opus (approx): ~83,532
Execution-Time: 1304.8 ms
```

The warning is yellow and `Execution-Time` is green on a color terminal. Entries marked *(approx)* use a close tokenizer family, not the vendor's own one.

---

## 📈 Tokenizers

```bash
mrg tokenizers list              # ids, aliases, which are cached
mrg -c                           # pick one interactively (or the 3 defaults without a terminal)
mrg -c mrg-my_project.txt --model gpt4o,claude
mrg -c --all                     # one entry per tokenizer family, sorted by token count
mrg tokenizers update            # re-download cached vocabularies
mrg tokenizers clean             # delete the cache
```

`--offline` never touches the network (it fails if a needed tokenizer is not cached); `--tokenizers none` on `merge` skips the statistics completely.

---

## 🪚 Splitting

```bash
mrg -m . --split 300K            # parts of at most 300,000 tokens for the heaviest tokenizer
mrg -m . --split                 # bare flag = 500K
```

Parts are written to a `mrg-<project>/` folder next to the output file as `mrg-<project>-part1.txt`, `mrg-<project>-part2.txt`, ... Every part has its own header (`part: 2/5`) and hash; part 1 carries the full tree, the others list only their own files. In a terminal `mrg` asks before splitting; `-y` answers yes, `--no-split` forbids it.

---

## 📄 License

Distributed under the [GNU Affero General Public License v3](https://www.gnu.org/licenses/agpl-3.0.html)<br>
See the LICENSE.txt file for more details.
