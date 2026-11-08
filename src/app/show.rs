//! `mrg show`: view the file contents of a document.

use super::{Ctx, Document, pick_document};
use crate::cli::args::ShowCmd;
use crate::error::Result;
use crate::output::format::split_body;
use crate::ui::pager;
use console::Term;

pub fn run(cmd: &ShowCmd, ctx: &mut Ctx) -> Result<()> {
    let path = pick_document(cmd.file.clone(), ctx)?;
    let doc = Document::load(&path)?;
    let (_, files) = split_body(doc.body()?, doc.format);
    if cmd.raw || !Term::stdout().is_term() {
        print!("{files}");
        return Ok(());
    }
    pager::view(&crate::util::display_path(&path), "md", files)
}
