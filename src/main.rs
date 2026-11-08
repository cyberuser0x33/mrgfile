//! Thin binary: argument handling and exit codes only.

use std::process::ExitCode;

fn main() -> ExitCode {
    match mrgfile::cli::run(std::env::args_os().collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(mrgfile::MrgError::Cancelled) => {
            eprintln!("\ncancelled");
            ExitCode::from(130)
        }
        Err(mrgfile::MrgError::Reported(code)) => ExitCode::from(code),
        Err(e) => {
            use mrgfile::ui::color::{self, Stream};
            eprintln!("{}", color::paint(Stream::Err, color::RED, &format!("error: {e}")));
            ExitCode::from(e.exit_code())
        }
    }
}
