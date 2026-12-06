//! `mrg tokens`

use super::{Ctx, pick_document};
use crate::cli::args::TokensCmd;
use crate::error::{IoContext, MrgError, Result};
use crate::scan::binary::{self, Classified};
use crate::tokens::{self, registry::Registry};
use crate::util::{
    fmt::thousands,
    timer::{Stopwatch, format_duration},
};
use rayon::prelude::*;

pub fn run(cmd: &TokensCmd, ctx: &mut Ctx) -> Result<()> {
    let mut sw = Stopwatch::start();
    let path = sw.paused(|| pick_document(cmd.file.clone(), ctx))?;
    let bytes = std::fs::read(&path).at(&path)?;
    let text = match binary::classify(&bytes) {
        Classified::Text(t) => t,
        Classified::Binary(r) => {
            return Err(MrgError::usage(format!("{} is not a text file ({r})", crate::util::path::pretty(&path))));
        }
    };

    let registry = Registry::load();
    let entries = if cmd.all {
        registry.unique_families()
    } else if !cmd.model.is_empty() {
        registry.resolve(&cmd.model)?
    } else if ctx.interactive() {
        let names: Vec<String> = registry.entries().iter().map(|e| e.label()).collect();
        let i = sw.paused(|| ctx.prompter.select("Select a tokenizer", &names, 0))?;
        vec![&registry.entries()[i]]
    } else {
        registry.defaults()
    };

    let ui = ctx.ui;
    sw.paused(|| {
        let mut say = |m: &str| ui.info(m);
        tokens::prefetch(&entries, ctx.offline, &mut say)
    })?;
    let counters = tokens::load(&entries)?;

    // Each tokenizer on its own thread; a single file cannot be split without changing counts.
    let labels = counters.labels();
    let mut rows: Vec<(String, usize)> =
        (0..counters.len()).into_par_iter().map(|i| (labels[i].to_string(), counters.count_all_one(i, text))).collect();
    rows.sort_by_key(|r| r.1);

    ui.info(&format!("File: {}", ui.path(&path)));
    for (label, n) in &rows {
        ui.result(&format!("{label}: ~{}", thousands(*n)));
    }
    ui.exec_time(&format!("Execution-Time: {}", format_duration(sw.elapsed())));
    Ok(())
}
