//! Parsing and formatting of byte sizes and token limits.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeParseError(pub String);

impl fmt::Display for SizeParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SizeParseError {}

/// Parses `100`, `100b`, `1.5kb`, `2 MB`, `1G` (binary multiples: 1 KB = 1024 B).
pub fn parse_size(input: &str) -> Result<u64, SizeParseError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(SizeParseError("empty size".into()));
    }
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let (num, suffix) = s.split_at(split);
    let value: f64 = num.parse().map_err(|_| SizeParseError(format!("invalid number in size: '{num}'")))?;
    let mult: f64 = match suffix.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 1.0,
        "K" | "KB" | "KIB" => 1024.0,
        "M" | "MB" | "MIB" => 1024.0 * 1024.0,
        "G" | "GB" | "GIB" => 1024.0 * 1024.0 * 1024.0,
        other => return Err(SizeParseError(format!("unknown size suffix: '{other}'"))),
    };
    Ok((value * mult) as u64)
}

/// Parses a token limit: `500000`, `350K`, `1.2M` (decimal multiples).
pub fn parse_token_limit(input: &str) -> Result<usize, SizeParseError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(SizeParseError("empty token limit".into()));
    }
    let (num, mult) = match s.as_bytes()[s.len() - 1] {
        b'k' | b'K' => (&s[..s.len() - 1], 1_000.0),
        b'm' | b'M' => (&s[..s.len() - 1], 1_000_000.0),
        _ => (s, 1.0),
    };
    let value: f64 = num.trim().parse().map_err(|_| SizeParseError(format!("invalid token limit: '{input}'")))?;
    if value <= 0.0 {
        return Err(SizeParseError("token limit must be positive".into()));
    }
    Ok((value * mult) as usize)
}

/// Human readable size (`1.50 KB`).
pub fn format_size(size: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if size >= GB {
        format!("{:.2} GB", size as f64 / GB as f64)
    } else if size >= MB {
        format!("{:.2} MB", size as f64 / MB as f64)
    } else if size >= KB {
        format!("{:.2} KB", size as f64 / KB as f64)
    } else {
        format!("{size} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_size("100b").unwrap(), 100);
        assert_eq!(parse_size("100 B").unwrap(), 100);
        assert_eq!(parse_size("1.5kb").unwrap(), 1536);
        assert_eq!(parse_size("2mb").unwrap(), 2 * 1024 * 1024);
        assert_eq!(parse_size("1GB").unwrap(), 1024 * 1024 * 1024);
        assert_eq!(parse_size("64").unwrap(), 64);
        assert!(parse_size("invalid").is_err());
        assert!(parse_size("").is_err());
        assert!(parse_size("5 parsecs").is_err());
    }

    #[test]
    fn token_limits() {
        assert_eq!(parse_token_limit("500000").unwrap(), 500_000);
        assert_eq!(parse_token_limit("350K").unwrap(), 350_000);
        assert_eq!(parse_token_limit("1.2M").unwrap(), 1_200_000);
        assert!(parse_token_limit("0").is_err());
        assert!(parse_token_limit("abc").is_err());
    }

    #[test]
    fn formatting() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.50 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.00 MB");
    }
}
