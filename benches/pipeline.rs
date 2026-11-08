//! Micro-benchmarks for the hot, dependency-free parts. Run: `cargo bench`.
//! Record the numbers next to the v0.1.14 baseline in docs/BENCHMARKS.md.

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use mrgfile::output::format::{Format, write_block};
use mrgfile::process::fallback;
use mrgfile::scan::binary::classify;
use mrgfile::tree::{Item, Kind, RenderOpts, Style, render};

fn sample_source() -> String {
    "fn main() { // comment\n    let s = \"text // not a comment\";\n}\n".repeat(2000)
}

fn bench(c: &mut Criterion) {
    let src = sample_source();
    c.bench_function("classify_text_100KB", |b| b.iter(|| classify(black_box(src.as_bytes()))));

    let mut out = String::with_capacity(src.len());
    c.bench_function("minify_fallback_100KB", |b| {
        b.iter(|| {
            out.clear();
            fallback::minify(black_box(&src), "rs", &mut out);
        })
    });

    let mut block = String::with_capacity(src.len() + 64);
    c.bench_function("write_block_md_100KB", |b| {
        b.iter(|| {
            block.clear();
            write_block(Format::Md, "src/main.rs", black_box(&src), &mut block);
        })
    });

    let paths: Vec<String> = (0..5000).map(|i| format!("pkg{}/src/mod{}/file{}.rs", i % 40, i % 400, i)).collect();
    let items: Vec<Item<'_>> = paths.iter().map(|p| Item::new(p, Kind::File)).collect();
    let mut tree = String::new();
    for (name, style) in [("compact", Style::Compact), ("pretty", Style::Pretty)] {
        c.bench_function(&format!("tree_{name}_5000_files"), |b| {
            b.iter(|| {
                tree.clear();
                render(black_box(&items), "bench", RenderOpts { style, depth: None }, &mut tree);
            })
        });
    }
}

criterion_group!(benches, bench);
criterion_main!(benches);
