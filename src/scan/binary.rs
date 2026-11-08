//! Binary detection. Binary files are never listed in `.mrgignore`;
//! they are recognised here (extension table, magic bytes, NUL bytes, UTF-8 validity).

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Why a file is considered binary (shown by `--debug`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinaryReason {
    Extension,
    Magic(&'static str),
    Nul(usize),
    InvalidUtf8(usize),
    Utf16,
}

impl fmt::Display for BinaryReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Extension => f.write_str("extension"),
            Self::Magic(n) => write!(f, "magic:{n}"),
            Self::Nul(o) => write!(f, "NUL@{o}"),
            Self::InvalidUtf8(o) => write!(f, "invalid UTF-8@{o}"),
            Self::Utf16 => f.write_str("UTF-16 BOM"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Classified<'a> {
    Text(&'a str),
    Binary(BinaryReason),
}

const PROBE_LEN: usize = 8192;

/// Lowercases `ext` into a stack buffer (no allocation) and matches it.
fn with_lower<R>(ext: &str, f: impl FnOnce(&str) -> R) -> Option<R> {
    let b = ext.as_bytes();
    if b.is_empty() || b.len() > 12 || !b.is_ascii() {
        return None;
    }
    let mut buf = [0u8; 12];
    for (i, c) in b.iter().enumerate() {
        buf[i] = c.to_ascii_lowercase();
    }
    std::str::from_utf8(&buf[..b.len()]).ok().map(f)
}

/// Extensions that are binary for all practical purposes.
pub fn is_known_binary_ext(ext: &str) -> bool {
    with_lower(ext, |e| {
        matches!(
            e,
            // images / design
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "ico" | "icns" | "webp" | "tif" | "tiff"
                | "psd" | "heic" | "heif" | "avif" | "raw" | "cr2" | "nef"
                // audio / video
                | "mp3" | "mp4" | "mkv" | "avi" | "mov" | "wav" | "flac" | "ogg" | "webm" | "m4a"
                | "aac" | "wmv" | "mpg" | "mpeg"
                // archives
                | "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "jar"
                | "war" | "ear" | "apk" | "aab" | "ipa" | "dmg" | "iso" | "img" | "deb" | "rpm"
                // compiled / native
                | "exe" | "dll" | "so" | "dylib" | "a" | "lib" | "o" | "obj" | "class" | "pyc"
                | "pyo" | "pyd" | "wasm" | "bin" | "rlib" | "rmeta" | "pdb" | "ilk" | "node"
                // documents
                | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
                // fonts
                | "ttf" | "otf" | "woff" | "woff2" | "eot"
                // data
                | "sqlite" | "sqlite3" | "db" | "mdb" | "parquet" | "npy" | "npz" | "pkl"
                | "pickle" | "onnx" | "pt" | "pth" | "safetensors" | "ckpt" | "h5" | "hdf5"
                | "lockb"
        )
    })
    .unwrap_or(false)
}

/// Extensions that are almost certainly text: the 8 KiB head probe is skipped for them
/// (full UTF-8 validation still happens once, while the file is processed).
pub fn is_known_text_ext(ext: &str) -> bool {
    with_lower(ext, |e| {
        matches!(
            e,
            "rs" | "py"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "ts"
                | "tsx"
                | "go"
                | "java"
                | "kt"
                | "kts"
                | "c"
                | "h"
                | "cc"
                | "cpp"
                | "cxx"
                | "hpp"
                | "hh"
                | "cs"
                | "php"
                | "rb"
                | "swift"
                | "dart"
                | "scala"
                | "lua"
                | "r"
                | "jl"
                | "ex"
                | "exs"
                | "erl"
                | "hs"
                | "ml"
                | "clj"
                | "sh"
                | "bash"
                | "zsh"
                | "fish"
                | "ps1"
                | "bat"
                | "cmd"
                | "md"
                | "markdown"
                | "txt"
                | "rst"
                | "toml"
                | "yaml"
                | "yml"
                | "json"
                | "jsonc"
                | "xml"
                | "html"
                | "htm"
                | "css"
                | "scss"
                | "sass"
                | "less"
                | "svg"
                | "sql"
                | "ini"
                | "cfg"
                | "conf"
                | "gradle"
                | "cmake"
                | "mk"
                | "tf"
                | "proto"
                | "graphql"
                | "gql"
                | "vue"
                | "svelte"
                | "csv"
                | "tsv"
                | "env"
                | "lock"
        )
    })
    .unwrap_or(false)
}

fn magic_name(head: &[u8]) -> Option<&'static str> {
    const TABLE: &[(&[u8], &str)] = &[
        (b"\x89PNG\r\n\x1a\n", "PNG"),
        (b"\xff\xd8\xff", "JPEG"),
        (b"GIF87a", "GIF"),
        (b"GIF89a", "GIF"),
        (b"%PDF-", "PDF"),
        (b"PK\x03\x04", "ZIP"),
        (b"\x1f\x8b", "GZIP"),
        (b"\x7fELF", "ELF"),
        (b"\0asm", "WASM"),
        (b"7z\xbc\xaf\x27\x1c", "7Z"),
        (b"SQLite format 3\0", "SQLite"),
        (b"\xca\xfe\xba\xbe", "Mach-O/Java"),
    ];
    TABLE.iter().find(|(m, _)| head.starts_with(m)).map(|(_, n)| *n)
}

/// Classifies a full file image. `bytes` must be the whole file.
pub fn classify(bytes: &[u8]) -> Classified<'_> {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        return Classified::Binary(BinaryReason::Utf16);
    }
    let body = bytes.strip_prefix(&[0xef, 0xbb, 0xbf][..]).unwrap_or(bytes);
    let head = &body[..body.len().min(PROBE_LEN)];
    if let Some(name) = magic_name(head) {
        return Classified::Binary(BinaryReason::Magic(name));
    }
    if let Some(pos) = memchr::memchr(0, head) {
        return Classified::Binary(BinaryReason::Nul(pos));
    }
    match std::str::from_utf8(body) {
        Ok(s) => Classified::Text(s),
        Err(e) => Classified::Binary(BinaryReason::InvalidUtf8(e.valid_up_to())),
    }
}

/// Cheap probe for files with an unknown extension: reads at most 8 KiB.
pub fn probe_path(path: &Path) -> io::Result<Option<BinaryReason>> {
    let mut f = File::open(path)?;
    let mut buf = [0u8; PROBE_LEN];
    let mut filled = 0;
    while filled < buf.len() {
        let n = f.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    let head = &buf[..filled];
    if head.starts_with(&[0xff, 0xfe]) || head.starts_with(&[0xfe, 0xff]) {
        return Ok(Some(BinaryReason::Utf16));
    }
    let head = head.strip_prefix(&[0xef, 0xbb, 0xbf][..]).unwrap_or(head);
    if let Some(name) = magic_name(head) {
        return Ok(Some(BinaryReason::Magic(name)));
    }
    Ok(memchr::memchr(0, head).map(BinaryReason::Nul))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_tables() {
        assert!(is_known_binary_ext("PNG"));
        assert!(is_known_binary_ext("exe"));
        assert!(!is_known_binary_ext("rs"));
        assert!(!is_known_binary_ext("svg"));
        assert!(!is_known_binary_ext(""));
        assert!(is_known_text_ext("RS"));
        assert!(!is_known_text_ext("weird"));
    }

    #[test]
    fn classify_variants() {
        assert_eq!(classify(b"hello\nworld"), Classified::Text("hello\nworld"));
        assert_eq!(classify(b"\xef\xbb\xbfhi"), Classified::Text("hi"));
        assert_eq!(classify(b"hello\0world"), Classified::Binary(BinaryReason::Nul(5)));
        assert_eq!(classify(b"\xff\xfeh\0i\0"), Classified::Binary(BinaryReason::Utf16));
        assert!(matches!(classify(b"ab\xffcd"), Classified::Binary(BinaryReason::InvalidUtf8(2))));
        assert!(matches!(classify(b"\x89PNG\r\n\x1a\n\0\0"), Classified::Binary(BinaryReason::Magic("PNG"))));
        assert_eq!(classify(b""), Classified::Text(""));
    }

    #[test]
    fn reason_display() {
        assert_eq!(BinaryReason::Nul(12).to_string(), "NUL@12");
        assert_eq!(BinaryReason::Magic("PNG").to_string(), "magic:PNG");
    }
}
