# Migrating 0.1.x -> 0.2.0

0.1.x flags are **not supported** in 0.2.0: `mrg -g URL` fails with "unexpected argument". Short forms exist only for the three most used commands: `-m` merge, `-u` update, `-c` tokens. Note that `-c` used to mean *combine* in 0.1.x.

| 0.1.x | 0.2.0 |
|---|---|
| `mrg -c [DIR]` / `combine` | `mrg merge [DIR]` or `mrg -m [DIR]` |
| `mrg -g URL [DIR]` / `get` | `mrg clone URL [--rev REF] [--out DIR]` |
| `mrg -u [DIR]` | `mrg update [DIR]` or `mrg -u [DIR]` (same spelling, now a subcommand) |
| `mrg -S [FILE]` / `structure` | `mrg tree [FILE]` |
| `mrg -f [FILE]` / `file` | `mrg show [FILE]` |
| `mrg -t [FILE]` | `mrg tokens [FILE]` or `mrg -c [FILE]` |
| `mrg --tb [FILE]` | `mrg tokens [FILE] --all` |
| `-s SIZE` / `--size` | `-s` / `--max-file-size SIZE` |
| `-i` / `--ignore` | `--large-files include` |
| `--only P...` | `--include P1,P2` |
| `-o P...` | **removed** (`-o` is now `--output`); use `--include` |
| `-p` | `--mode ask` |
| `--pattern-full` / `--pattern-min` | `--mode full` / `--mode minify` |
| `--pattern-max [d=..,f=..]` | `--mode skeleton --skeleton-scope d=..,f=..` |
| `--all-structure` | `--tree-scope all` |
| `--notsplit` | `--no-split` |

Behaviour changes worth knowing: compact tree by default (`--tree pretty` for the old look), `.mrgignore` is read from the target directory, binaries are skipped automatically (re-run `mrg init --upgrade` to add missing text-file patterns; remove binary patterns by hand if you like), parts are written beside `-o`, hidden files follow `.mrgignore`.

The document header is shorter: no `format`, `tree` or `content` fields, and the timestamps read `2026-11-07//15:16:41` (UTC) and `2026-11-07//16:16:41 +01:00` (local). The block layout (`md`/`xml`/`plain`) is recognised from the body.
