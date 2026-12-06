//! Library error type with stable process exit codes.
//! The library never calls `std::process::exit`; only `main` maps errors to codes.

use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum MrgError {
    #[error("{0}")]
    Usage(String),
    #[error("{}: {source}", crate::util::path::pretty(path))]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    IoPlain(#[from] io::Error),
    #[error("cancelled")]
    Cancelled,
    #[error("git: {0}")]
    Git(String),
    #[error("tokenizer: {0}")]
    Tokenizer(String),
    #[error("network: {0}")]
    Network(String),
    #[error("hash mismatch: header says {expected}, content is {actual}")]
    HashMismatch { expected: String, actual: String },
    #[error("{0}")]
    Other(String),
    /// Already reported to the user (e.g. clap printed its own message); only the code is left.
    #[error("")]
    Reported(u8),
}

pub type Result<T> = std::result::Result<T, MrgError>;

impl MrgError {
    pub fn io(path: &Path, source: io::Error) -> Self {
        Self::Io { path: path.to_path_buf(), source }
    }

    pub fn usage(msg: impl Into<String>) -> Self {
        Self::Usage(msg.into())
    }

    /// 0 ok | 1 generic | 2 usage | 3 verify failed | 4 network | 5 git | 6 tokenizer | 130 Ctrl-C
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => 2,
            Self::HashMismatch { .. } => 3,
            Self::Network(_) => 4,
            Self::Git(_) => 5,
            Self::Tokenizer(_) => 6,
            Self::Cancelled => 130,
            Self::Reported(c) => *c,
            _ => 1,
        }
    }
}

/// `result.at(path)?` attaches the path to I/O errors.
pub trait IoContext<T> {
    fn at(self, path: &Path) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T> {
        self.map_err(|e| MrgError::io(path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert_eq!(MrgError::usage("x").exit_code(), 2);
        assert_eq!(MrgError::Cancelled.exit_code(), 130);
        assert_eq!(MrgError::Other("x".into()).exit_code(), 1);
    }
}
