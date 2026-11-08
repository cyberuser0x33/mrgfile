//! `mrg init`

use super::Ctx;
use crate::cli::args::InitArgs;
use crate::config::presets::{self, Preset};
use crate::error::{IoContext, MrgError, Result};

pub fn run(args: &InitArgs, ctx: &mut Ctx) -> Result<()> {
    if args.list_presets {
        for p in presets::PRESETS {
            ctx.ui.result(&format!(
                "{:<8} {}  (aliases: {}; markers: {})",
                p.name,
                p.title,
                p.aliases.join(", "),
                p.markers.join(", ")
            ));
        }
        return Ok(());
    }
    if !args.dir.is_dir() {
        return Err(MrgError::usage(format!("{} is not a directory", args.dir.display())));
    }

    let mut selected: Vec<&'static Preset> = Vec::new();
    for name in &args.preset {
        let p = presets::find(name)
            .ok_or_else(|| MrgError::usage(format!("unknown preset '{name}' (see --list-presets)")))?;
        if !selected.iter().any(|s| s.name == p.name) {
            selected.push(p);
        }
    }
    if args.detect || (args.preset.is_empty() && !args.upgrade) {
        for p in presets::detect(&args.dir) {
            if !selected.iter().any(|s| s.name == p.name) {
                selected.push(p);
            }
        }
    }

    let path = args.dir.join(crate::config::settings::IGNORE_FILE);
    let fresh = presets::compose(&selected);
    let names: Vec<&str> = selected.iter().map(|p| p.name).collect();
    let described = if names.is_empty() { "base".to_string() } else { format!("base + {}", names.join(", ")) };

    if path.exists() {
        if args.upgrade {
            let existing = std::fs::read_to_string(&path).at(&path)?;
            match presets::upgrade(&existing, &fresh) {
                Some(text) => {
                    std::fs::write(&path, text).at(&path)?;
                    ctx.ui.info(&format!("[+] Upgraded {} ({described})", path.display()));
                }
                None => ctx.ui.info("[=] .mrgignore already contains everything from the template"),
            }
            return Ok(());
        }
        if !args.force {
            let overwrite = ctx.prompter.confirm(&format!("{} exists. Overwrite?", path.display()), false)?;
            if !overwrite {
                ctx.ui.info("[!] Kept the existing file (use --upgrade to add missing patterns).");
                return Ok(());
            }
        }
    }
    std::fs::write(&path, fresh).at(&path)?;
    ctx.ui.info(&format!("[+] Created {} ({described})", path.display()));
    Ok(())
}
