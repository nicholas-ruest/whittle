//! Intake values: bounded source text, byte spans and content digests.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Largest accepted program, in bytes.
pub const MAX_SOURCE_BYTES: usize = 64 * 1024;

/// Half-open byte range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Span {
    /// First byte.
    pub start: usize,
    /// One past the last byte.
    pub end: usize,
}

impl Span {
    /// `end` is clamped so it never precedes `start`.
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end: end.max(start),
        }
    }
    /// True when the ranges share a byte.
    pub fn overlaps(self, o: Span) -> bool {
        self.start < o.end && o.start < self.end
    }
    /// True when `o` lies inside `self`.
    pub fn contains(self, o: Span) -> bool {
        self.start <= o.start && o.end <= self.end
    }
}

/// Why a program was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceError {
    /// Only whitespace.
    Empty,
    /// Larger than [`MAX_SOURCE_BYTES`].
    TooLarge,
    /// Contains NUL.
    Binary,
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "source is empty",
            Self::TooLarge => "source exceeds 64 KiB",
            Self::Binary => "source contains NUL bytes",
        })
    }
}
impl std::error::Error for SourceError {}

/// Checks intake bounds.
pub fn admit(text: &str) -> Result<(), SourceError> {
    if text.len() > MAX_SOURCE_BYTES {
        Err(SourceError::TooLarge)
    } else if text.trim().is_empty() {
        Err(SourceError::Empty)
    } else if text.contains('\0') {
        Err(SourceError::Binary)
    } else {
        Ok(())
    }
}

/// Lower-case hex SHA-256.
pub fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_are_enforced() {
        assert_eq!(admit("  \n"), Err(SourceError::Empty));
        assert_eq!(
            admit(&"a".repeat(MAX_SOURCE_BYTES + 1)),
            Err(SourceError::TooLarge)
        );
        assert_eq!(admit("a\0"), Err(SourceError::Binary));
        assert!(admit("fn main() {}").is_ok());
    }
    #[test]
    fn touching_spans_do_not_overlap() {
        assert!(!Span::new(0, 2).overlaps(Span::new(2, 4)));
        assert!(Span::new(0, 5).contains(Span::new(2, 4)));
        assert_eq!(&digest("abc")[..8], "ba7816bf");
    }
}
