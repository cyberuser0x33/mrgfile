//! tree-sitter integration. Every grammar sits behind a cargo feature; without it the
//! pure-Rust fallbacks in `process::fallback` are used.

use std::cell::RefCell;
use tree_sitter::{Language, Parser, Tree};

pub mod c_cpp;
pub mod go;
pub mod java;
pub mod js_ts;
pub mod python;
pub mod rust;

/// `kind` node with the node kinds that may contain its body.
pub struct Decl {
    pub kind: &'static str,
    pub bodies: &'static [&'static str],
}

/// Declarative description of a language for the skeleton walker.
pub struct Spec {
    pub id: &'static str,
    /// Python-like: blocks introduced by `:` instead of braces.
    pub indent_blocks: bool,
    /// Nodes that are printed as `signature {` + children + `}`.
    pub containers: &'static [Decl],
    /// Nodes printed as `signature { ... }`.
    pub functions: &'static [Decl],
    /// Struct/enum-like nodes (body kept as a single `{ ... }`).
    pub types: &'static [Decl],
    /// Nodes that are simply descended into (`export_statement`, `decorated_definition`, ...).
    pub transparent: &'static [&'static str],
    /// Nodes printed verbatim (declarations without bodies).
    pub passthrough: &'static [&'static str],
}

pub struct Lang {
    pub language: Language,
    pub spec: &'static Spec,
}

/// Maps a file extension to a grammar (None when unsupported / feature disabled).
pub fn lang_for(ext: &str) -> Option<Lang> {
    match ext {
        #[cfg(feature = "lang-rust")]
        "rs" => Some(Lang { language: tree_sitter_rust::LANGUAGE.into(), spec: &rust::SPEC }),
        #[cfg(feature = "lang-python")]
        "py" => Some(Lang { language: tree_sitter_python::LANGUAGE.into(), spec: &python::SPEC }),
        #[cfg(feature = "lang-js")]
        "js" | "jsx" | "mjs" | "cjs" => {
            Some(Lang { language: tree_sitter_javascript::LANGUAGE.into(), spec: &js_ts::JS })
        }
        #[cfg(feature = "lang-ts")]
        "ts" => Some(Lang { language: tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(), spec: &js_ts::TS }),
        #[cfg(feature = "lang-ts")]
        "tsx" => Some(Lang { language: tree_sitter_typescript::LANGUAGE_TSX.into(), spec: &js_ts::TS }),
        #[cfg(feature = "lang-go")]
        "go" => Some(Lang { language: tree_sitter_go::LANGUAGE.into(), spec: &go::SPEC }),
        #[cfg(feature = "lang-java")]
        "java" => Some(Lang { language: tree_sitter_java::LANGUAGE.into(), spec: &java::SPEC }),
        #[cfg(feature = "lang-c")]
        "c" | "h" => Some(Lang { language: tree_sitter_c::LANGUAGE.into(), spec: &c_cpp::C }),
        #[cfg(feature = "lang-c")]
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => {
            Some(Lang { language: tree_sitter_cpp::LANGUAGE.into(), spec: &c_cpp::CPP })
        }
        _ => None,
    }
}

thread_local! {
    static PARSER: RefCell<Parser> = RefCell::new(Parser::new());
}

/// Parses `src` with the thread-local parser (no per-file parser allocation).
pub fn parse(lang: &Lang, src: &str) -> Option<Tree> {
    PARSER.with(|p| {
        let mut p = p.borrow_mut();
        p.set_language(&lang.language).ok()?;
        p.parse(src, None)
    })
}
