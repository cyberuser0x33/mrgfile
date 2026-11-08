//! `mrg clone`: shallow clone into a temp dir, merge, delete. The clone time is *not*
//! part of `Execution-Time` (the timer starts inside `merge::run`).

use super::{
    Ctx,
    merge::{self, MergeReport, MergeRequest, SourceInfo},
};
use crate::cli::args::CloneCmd;
use crate::error::Result;
use crate::git::{clone::clone_shallow, url};
use crate::ui::progress;

pub fn run(cmd: &CloneCmd, ctx: &mut Ctx) -> Result<MergeReport> {
    url::validate_url(&cmd.url).map_err(|e| crate::MrgError::usage(e.to_string()))?;
    let project = url::project_name(&cmd.url);
    let tmp = tempfile::Builder::new().prefix("mrg-clone-").tempdir()?;

    let spinner = progress::spinner(&format!("Cloning {} (depth 1) ...", url::sanitize_url(&cmd.url)), ctx.ui.quiet);
    let ui = ctx.ui;
    let mut note = |m: &str| ui.verbose(m);
    let outcome = clone_shallow(&cmd.url, cmd.rev.as_deref(), tmp.path(), &mut note);
    spinner.finish_and_clear();
    let outcome = outcome?;
    ui.verbose(&format!("cloned with {} backend", outcome.backend));

    let req = MergeRequest {
        root: tmp.path().to_path_buf(),
        project: Some(project),
        source: Some(SourceInfo { url: url::sanitize_url(&cmd.url), rev: cmd.rev.clone(), commit: outcome.commit }),
        args: &cmd.args,
        is_update: false,
        ephemeral_root: true,
        out_dir: cmd.out.clone(),
    };
    let report = merge::run(req, ctx);
    drop(tmp); // removed even when the merge failed
    report
}
