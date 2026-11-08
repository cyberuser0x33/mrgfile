//! Splitting of an already written document into token-bounded parts.
//!
//! The full document is produced once into a temporary file while per-file block offsets
//! and token counts are recorded. Parts are then assembled by copying byte ranges, so files
//! are never re-read from the project, re-processed or re-tokenized.

use super::writer::PartWriter;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Location of one file block inside the full body.
#[derive(Debug, Clone, Copy)]
pub struct BlockRef {
    pub offset: u64,
    pub len: u64,
}

/// Greedy partitioning. `tokens(block, counter)` returns the token count of a block for a
/// tokenizer; a part is closed as soon as *any* tokenizer would exceed `limit`.
/// `overhead[counter]` is reserved in every part for header + tree.
pub fn plan(
    blocks: usize,
    counters: usize,
    tokens: impl Fn(usize, usize) -> usize,
    limit: usize,
    overhead: &[usize],
) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    if blocks == 0 {
        return parts;
    }
    let base = |c: usize| overhead.get(c).copied().unwrap_or(0);
    let mut start = 0;
    let mut sums: Vec<usize> = (0..counters).map(base).collect();
    for i in 0..blocks {
        let would_exceed = (0..counters).any(|c| sums[c] + tokens(i, c) > limit);
        if would_exceed && i > start {
            parts.push(start..i);
            start = i;
            for (c, s) in sums.iter_mut().enumerate() {
                *s = base(c);
            }
        }
        for (c, s) in sums.iter_mut().enumerate() {
            *s += tokens(i, c);
        }
    }
    parts.push(start..blocks);
    parts
}

#[derive(Debug, Clone)]
pub struct WrittenPart {
    pub path: PathBuf,
    pub bytes: u64,
    pub hash_hex: String,
}

/// Assembles every part. `header_for(part, total)` must render with `header::PLACEHOLDER`;
/// `tree_for(part, range)` returns the tree section text for that part.
#[allow(clippy::too_many_arguments)]
pub fn write_parts(
    src: &mut File,
    src_body_start: u64,
    blocks: &[BlockRef],
    parts: &[Range<usize>],
    dest_dir: &Path,
    file_name_for: impl Fn(usize) -> String,
    header_for: impl Fn(usize, usize) -> String,
    tree_for: impl Fn(usize, &Range<usize>) -> String,
) -> io::Result<Vec<WrittenPart>> {
    std::fs::create_dir_all(dest_dir)?;
    let total = parts.len();
    let mut written = Vec::with_capacity(total);
    let mut buf: Vec<u8> = Vec::new();

    for (n, range) in parts.iter().enumerate() {
        let part_no = n + 1;
        let mut w = PartWriter::create(dest_dir, header_for(part_no, total))?;
        let tree = tree_for(part_no, range);
        w.write_body(tree.as_bytes())?;
        for b in &blocks[range.clone()] {
            buf.clear();
            buf.resize(b.len as usize, 0);
            src.seek(SeekFrom::Start(src_body_start + b.offset))?;
            src.read_exact(&mut buf)?;
            w.write_body(&buf)?;
        }
        let fin = w.finish()?;
        let path = dest_dir.join(file_name_for(part_no));
        let bytes = fin.body_start + fin.body_len + super::header::DELIM.len() as u64;
        let hash_hex = fin.hash_hex.clone();
        fin.file.persist(&path).map_err(|e| e.error)?;
        written.push(WrittenPart { path, bytes, hash_hex });
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_greedy() {
        // 6 blocks of 40 tokens, limit 100, overhead 10 -> 2 blocks per part (10+80=90; 3 would be 130)
        let p = plan(6, 1, |_, _| 40, 100, &[10]);
        assert_eq!(p, vec![0..2, 2..4, 4..6]);
    }

    #[test]
    fn plan_any_tokenizer_triggers() {
        // counter 1 is twice as heavy
        let p = plan(4, 2, |_, c| if c == 0 { 10 } else { 20 }, 45, &[0, 0]);
        assert_eq!(p, vec![0..2, 2..4]);
    }

    #[test]
    fn oversize_single_block_gets_own_part() {
        let p = plan(3, 1, |i, _| if i == 1 { 500 } else { 10 }, 100, &[0]);
        assert_eq!(p, vec![0..1, 1..2, 2..3]);
    }

    #[test]
    fn empty() {
        assert!(plan(0, 1, |_, _| 0, 10, &[0]).is_empty());
    }
}
