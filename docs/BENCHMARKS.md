# Benchmarks

Not measured yet: the 0.2.0 code was written in an environment without crates.io access.
Procedure (fill in the table, keep v0.1.14 as the baseline):

```
cargo install hyperfine
git checkout v0.1.14 && cargo build --release && cp target/release/mrg /tmp/mrg-old
git checkout main      && cargo build --release
hyperfine -w 2 '/tmp/mrg-old -c <repo>' 'target/release/mrg merge <repo> --tokenizers none -o /tmp/out.txt --yes'
# memory/allocations: heaptrack or `cargo run --release --features dhat` ; binary size: cargo bloat --release --crates
# tree tokens: render with --tree pretty and --tree compact, count with `mrg tokens --all`
cargo bench
```

| metric | 0.1.14 | 0.2.0 |
|---|---|---|
| wall time, small / medium / monorepo | | |
| peak RSS | | |
| allocations per 1000 files | | |
| crates (`cargo tree \| wc -l`) | | |
| release binary size | | |
| tree tokens (target <= 40 % of pretty) | | |
