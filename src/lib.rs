//! mrgfile: merge project files into one structured document for LLM context.
//!
//! Layering (each layer only depends on the ones below it):
//! `cli` -> `app` -> { `scan`, `process`, `tree`, `output`, `tokens`, `git`, `ui` } -> `config`, `util`.

#![forbid(unsafe_code)]

pub mod app;
pub mod cli;
pub mod config;
pub mod error;
pub mod git;
pub mod output;
pub mod process;
pub mod scan;
pub mod tokens;
pub mod tree;
pub mod ui;
pub mod util;

pub use error::{MrgError, Result};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Output of `mrg --version`. Printed by `cli::run` itself because clap always prepends the program
/// name (`mrg `) to its own version output.
pub const LONG_VERSION: &str =
    concat!("MERGE FILE\nBuild-Release: ", env!("CARGO_PKG_VERSION"), "\nRepository: ", env!("CARGO_PKG_REPOSITORY"));
