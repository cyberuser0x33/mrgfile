//! `mrg verify`: recompute SHA3-256 of the body and compare with the header.

use super::{Ctx, Document};
use crate::cli::args::VerifyCmd;
use crate::error::{MrgError, Result};
use crate::output::hasher::sha3_hex;
use crate::util::path::pretty;

pub fn run(cmd: &VerifyCmd, ctx: &mut Ctx) -> Result<()> {
    let mut failed = None;
    for path in &cmd.files {
        let doc = Document::load(path)?;
        let expected = doc
            .header
            .get("sha3-256")
            .ok_or_else(|| MrgError::usage(format!("{}: header has no sha3-256 field", pretty(path))))?
            .to_string();
        let actual = sha3_hex(&doc.bytes[doc.loc.body_start..doc.loc.body_end]);
        if expected.eq_ignore_ascii_case(&actual) {
            ctx.ui.result(&format!("OK      {}  {actual}", pretty(path)));
        } else {
            ctx.ui.result(&format!("FAILED  {}  header {expected} != content {actual}", pretty(path)));
            failed.get_or_insert(MrgError::HashMismatch { expected, actual });
        }
    }
    failed.map_or(Ok(()), Err)
}
