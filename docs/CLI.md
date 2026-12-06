# CLI reference (0.2.1)

Global flags (any position): `-v/--verbose`, `--debug`, `-q/--quiet`, `--non-interactive`, `-y/--yes`, `--offline`, `--color auto|always|never`.

`mrg -h` prints the global flags and then **every flag of every command** (generated from the code, so it is always current); `mrg <command> -h` shows one command.

Short forms of the most used commands: **`-m`** = `merge`, **`-u`** = `update`, **`-c`** = `tokens` (e.g. `mrg -m .`, `mrg -u .`, `mrg -c mrg-app.txt --all`).

| Command | Purpose |
|---|---|
| `mrg init [DIR] [--preset a,b] [--detect] [--list-presets] [--upgrade] [--force]` | create/upgrade `.mrgignore` |
| `mrg merge` / `mrg -m [DIR] [MERGE OPTIONS]` | merge a directory |
| `mrg update` / `mrg -u [DIR] [MERGE OPTIONS]` | merge again, overwrite silently |
| `mrg clone URL [--rev REF] [--out DIR] [MERGE OPTIONS]` (alias `get`) | shallow clone → merge → delete clone |
| `mrg tree [FILE] [--paths]` (alias `structure`) | tree from a merged document |
| `mrg show [FILE] [--raw]` (alias `file`) | view contents |
| `mrg tokens` / `mrg -c [FILE] [--model a,b \| --all]` | count tokens |
| `mrg verify FILE...` | check SHA3-256 |
| `mrg tokenizers list \| update [IDS] \| clean` | tokenizer cache |
| `mrg completions SHELL` | shell completions |
| `mrg setup-icons [--profile FILE] [--dry-run] [--remove]` | add (or remove) a Terminal-Icons icon for `.mrgignore` in the PowerShell profile; asks first |

## Merge options

**Selection:** `--include PATTERNS`, `--exclude PATTERNS`, `--no-gitignore`, `--no-mrgignore`, `--no-hidden`
**Processing:** `--mode full|minify|skeleton|ask`, `--skeleton-scope d=src,f=main.rs`
**Size:** `-s/--max-file-size 100kb`, `--large-files ask|include|skip`
**Output:** `-o/--output PATH|-|DIR`, `--format md|xml|plain`, `--split [TOKENS]`, `--no-split`, `--no-update-gitignore`
**Tree:** `--tree compact|pretty|none`, `--tree-scope included|all`, `--tree-depth N`, `--count-ignored`
**Tokens:** `--tokenizers LIST|none`
**Safety:** `--no-secret-scan`

Exit codes: 0 ok, 2 usage, other codes per `MrgError::exit_code()`.
Colors: warnings are yellow, errors red, the final `Execution-Time` line green. `auto` colors only terminals and honours `NO_COLOR`; `CLICOLOR_FORCE=1` forces colors into pipes. Paths in messages and prompts are shown in the native form of the platform without the Windows `\\?\` prefix; the full path in a prompt is highlighted green (same color rules). 0.1.x flags are not supported, see `MIGRATION-0.1-to-0.2.md`.
