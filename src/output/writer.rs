//! Streaming document writer.
//!
//! * One pass: header (fixed-width hash placeholder) -> body (hashed on the fly) -> footer.
//! * The 64 hash digits are patched in place with a single `seek`, so there is no second
//!   temporary file and no copy of the body (0.1.x wrote the body twice).
//! * Output goes to a `NamedTempFile` in the destination directory and is `persist`ed
//!   atomically (a crash may leave a hidden `.mrg-*.part` file in the destination directory;
//!   it is safe to delete).

use super::hasher::BodyHasher;
use super::header::{DELIM, HASH_LEN, hash_offset};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use tempfile::NamedTempFile;

pub struct PartWriter {
    out: BufWriter<NamedTempFile>,
    hasher: BodyHasher,
    header: String,
    hash_at: u64,
    body_len: u64,
}

pub struct Finished {
    pub file: NamedTempFile,
    /// Header with the real hash patched in.
    pub header: String,
    pub hash_hex: String,
    /// Offset of the first body byte inside `file`.
    pub body_start: u64,
    pub body_len: u64,
}

impl PartWriter {
    /// `header` must have been rendered with `header::PLACEHOLDER`.
    pub fn create(dir: &Path, header: String) -> io::Result<Self> {
        let hash_at = hash_offset(&header)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "header has no hash line"))?
            as u64;
        let tmp = tempfile::Builder::new().prefix(".mrg-").suffix(".part").tempfile_in(dir)?;
        let mut out = BufWriter::with_capacity(256 * 1024, tmp);
        out.write_all(header.as_bytes())?;
        out.write_all(DELIM)?;
        Ok(Self { out, hasher: BodyHasher::new(), header, hash_at, body_len: 0 })
    }

    /// Bytes of body written so far (= offset of the next block inside the body).
    pub fn body_len(&self) -> u64 {
        self.body_len
    }

    pub fn write_body(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.out.write_all(bytes)?;
        self.hasher.update(bytes);
        self.body_len += bytes.len() as u64;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<Finished> {
        self.out.write_all(DELIM)?;
        let mut file = self.out.into_inner().map_err(|e| e.into_error())?;
        let hash_hex = self.hasher.finish_hex();
        debug_assert_eq!(hash_hex.len(), HASH_LEN);
        {
            let f = file.as_file_mut();
            f.seek(SeekFrom::Start(self.hash_at))?;
            f.write_all(hash_hex.as_bytes())?;
            f.flush()?;
        }
        let at = self.hash_at as usize;
        let mut header = self.header;
        header.replace_range(at..at + HASH_LEN, &hash_hex);
        let body_start = (header.len() + DELIM.len()) as u64;
        Ok(Finished { file, header, hash_hex, body_start, body_len: self.body_len })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::hasher::sha3_hex;
    use crate::output::header::{Header, PLACEHOLDER, locate};
    use std::io::Read;

    #[test]
    fn writes_hashes_and_patches() {
        let dir = tempfile::tempdir().unwrap();
        let hdr = Header {
            version: "0.2.0",
            project: "t",
            created_utc: "u",
            created_local: "l",
            source: None,
            part: None,
            mode: "full",
            files: 1,
        }
        .render(PLACEHOLDER);

        let mut w = PartWriter::create(dir.path(), hdr).unwrap();
        w.write_body(b"hello ").unwrap();
        w.write_body(b"world\n").unwrap();
        let fin = w.finish().unwrap();
        assert_eq!(fin.hash_hex, sha3_hex(b"hello world\n"));

        let mut doc = Vec::new();
        fin.file.reopen().unwrap().read_to_end(&mut doc).unwrap();
        let loc = locate(&doc).unwrap();
        assert_eq!(&doc[loc.body_start..loc.body_end], b"hello world\n");
        assert_eq!(loc.body_start as u64, fin.body_start);
        assert!(std::str::from_utf8(&doc).unwrap().contains(&fin.hash_hex));
        assert_eq!(sha3_hex(&doc[loc.body_start..loc.body_end]), fin.hash_hex);
    }
}
