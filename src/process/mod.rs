//! Per-file content processing: full / minify / skeleton.

pub mod fallback;
pub mod lang;
pub mod minify;
pub mod scope;
pub mod skeleton;

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Minify,
    Skeleton,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Minify => "minify",
            Self::Skeleton => "skeleton",
        }
    }
}

/// `Full` borrows the input (zero copy); the other modes allocate one output string.
pub fn apply<'a>(mode: Mode, ext: &str, src: &'a str) -> Cow<'a, str> {
    match mode {
        Mode::Full => Cow::Borrowed(src),
        Mode::Minify => {
            let mut out = String::with_capacity(src.len() / 2);
            minify::minify(src, ext, &mut out);
            Cow::Owned(out)
        }
        Mode::Skeleton => {
            let mut out = String::with_capacity(src.len() / 4);
            skeleton::skeleton(src, ext, &mut out);
            Cow::Owned(out)
        }
    }
}
