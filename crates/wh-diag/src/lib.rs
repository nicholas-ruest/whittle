//! Diagnostics context: anti-corruption layer over rustc's JSON output.
use serde::{Deserialize, Serialize};
use wh_source::Span;

/// A diagnostic reduced to what Whittle relies on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Severity.
    pub level: String,
    /// Code such as `E0502`.
    pub code: Option<String>,
    /// Headline.
    pub message: String,
    /// Primary range.
    pub primary: Option<Span>,
    /// Secondary ranges, including those on attached notes.
    #[serde(default)]
    pub related: Vec<Span>,
}

#[derive(Deserialize)]
struct RawCode {
    code: String,
}
#[derive(Deserialize)]
struct RawSpan {
    byte_start: usize,
    byte_end: usize,
    is_primary: bool,
}
#[derive(Deserialize)]
struct Raw {
    level: String,
    message: String,
    code: Option<RawCode>,
    #[serde(default)]
    spans: Vec<RawSpan>,
    #[serde(default)]
    children: Vec<RawChild>,
}
#[derive(Deserialize)]
struct RawChild {
    #[serde(default)]
    spans: Vec<RawSpan>,
}

/// One JSON object per line; anything else is ignored.
pub fn decode(stderr: &str) -> Vec<Diagnostic> {
    stderr
        .lines()
        .filter_map(|l| serde_json::from_str::<Raw>(l).ok())
        .filter(|r| !(r.message.starts_with("aborting due to") || r.level == "failure-note"))
        .map(|r| Diagnostic {
            related: r
                .spans
                .iter()
                .filter(|s| !s.is_primary)
                .chain(r.children.iter().flat_map(|c| &c.spans))
                .map(|s| Span::new(s.byte_start, s.byte_end))
                .collect(),
            primary: r
                .spans
                .iter()
                .find(|s| s.is_primary)
                .map(|s| Span::new(s.byte_start, s.byte_end)),
            level: r.level,
            code: r.code.map(|c| c.code),
            message: r.message,
        })
        .collect()
}

/// Errors in compiler order.
pub fn errors(all: &[Diagnostic]) -> impl Iterator<Item = &Diagnostic> {
    all.iter().filter(|d| d.level.starts_with("error"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_primary_span_and_skips_noise() {
        let s = "not json\n{\"level\":\"error\",\"message\":\"mismatched types\",\"code\":{\"code\":\"E0308\"},\"spans\":[{\"byte_start\":4,\"byte_end\":6,\"is_primary\":true}]}\n{\"level\":\"error\",\"message\":\"aborting due to 1 previous error\",\"code\":null,\"spans\":[]}";
        let d = decode(s);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].primary, Some(Span::new(4, 6)));
        assert_eq!(errors(&d).count(), 1);
    }
}
