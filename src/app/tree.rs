//! `mrg tree`: print the tree section stored in a document.

use super::{Ctx, Document, pick_document};
use crate::cli::args::TreeCmd;
use crate::error::Result;
use crate::output::format::split_body;
use crate::tree::parse::parse_auto;

pub fn run(cmd: &TreeCmd, ctx: &mut Ctx) -> Result<()> {
    let path = pick_document(cmd.file.clone(), ctx)?;
    let doc = Document::load(&path)?;
    let body = doc.body()?;
    let (tree, _) = split_body(body, doc.format);
    if tree.is_empty() {
        ctx.ui.result("(this document was created with --tree none)");
        return Ok(());
    }
    if cmd.paths {
        let mut out = String::new();
        for item in parse_auto(tree.split_once('\n').map_or("", |(_, rest)| rest)) {
            out.push_str(&item.path);
            out.push('\n');
        }
        print!("{out}");
    } else {
        println!("{tree}");
    }
    Ok(())
}
