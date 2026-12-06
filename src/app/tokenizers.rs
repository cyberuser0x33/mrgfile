//! `mrg tokenizers list | update | clean`

use super::Ctx;
use crate::cli::args::TokenizersCmd;
use crate::error::{IoContext, Result};
use crate::tokens::{download, registry::Registry};

pub fn run(cmd: &TokenizersCmd, ctx: &mut Ctx) -> Result<()> {
    let registry = Registry::load();
    match cmd {
        TokenizersCmd::List => {
            ctx.ui.result(&format!("cache: {}", crate::util::path::pretty(&download::cache_dir()?)));
            for e in registry.entries() {
                let state = if download::is_cached(e) { "cached" } else { "-" };
                let flags =
                    format!("{}{}", if e.default { " [default]" } else { "" }, if e.approx { " [approx]" } else { "" });
                ctx.ui.result(&format!(
                    "{:<18} {:<8} family={:<14} {}{}  aliases: {}",
                    e.id,
                    state,
                    e.family,
                    e.display,
                    flags,
                    e.aliases.join(", ")
                ));
            }
        }
        TokenizersCmd::Update { ids } => {
            let targets: Vec<_> = if ids.is_empty() {
                registry.entries().iter().filter(|e| download::is_cached(e)).collect()
            } else {
                registry.resolve(ids)?
            };
            if targets.is_empty() {
                ctx.ui.info("nothing cached; tokenizers are downloaded on first use");
            }
            let ui = ctx.ui;
            for e in targets {
                let mut say = |m: &str| ui.info(m);
                download::refresh(e, &mut say)?;
                ui.info(&format!("[+] updated {}", e.id));
            }
        }
        TokenizersCmd::Clean => {
            let dir = download::cache_dir()?;
            let question = format!("Delete {}?", crate::ui::path_on(crate::ui::color::Stream::Err, &dir));
            if dir.is_dir() && ctx.prompter.confirm(&question, true)? {
                std::fs::remove_dir_all(&dir).at(&dir)?;
                ctx.ui.info("[+] cache removed");
            }
        }
    }
    Ok(())
}
