//! Identity context: what makes a smaller program fail "the same way".
use serde::{Deserialize, Serialize};
use wh_diag::{errors, Diagnostic};

/// Match policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strictness {
    /// Code, message and the text under the primary span.
    #[default]
    Strict,
    /// Code and message.
    Message,
    /// Code only; permits slippage to a different bug with the same code.
    Code,
}

/// The failure being preserved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signature {
    /// Error code.
    pub code: Option<String>,
    /// Headline with source locations removed.
    pub message: String,
    /// Normalised text under the primary span.
    pub anchor: String,
    /// Policy.
    pub strictness: Strictness,
    /// Every distinct error of the original. A candidate that raises any
    /// other error is refused, so reduction cannot add noise.
    #[serde(default)]
    pub allowed: Vec<String>,
}

fn key(d: &Diagnostic) -> String {
    format!("{} {}", d.code.as_deref().unwrap_or("-"), normalise(&d.message))
}

fn normalise(m: &str) -> String {
    // Closure types embed `file.rs:3:5`, which moves as code shrinks.
    m.split(' ').map(|w| if w.contains(".rs:") { "<loc>" } else { w }).collect::<Vec<_>>().join(" ")
}

fn anchor_of(source: &str, d: &Diagnostic) -> String {
    d.primary.and_then(|s| source.get(s.start..s.end)).map_or_else(String::new, |t| t.split_whitespace().collect::<Vec<_>>().join(" "))
}

impl Signature {
    /// Captures the first error.
    pub fn capture(source: &str, diags: &[Diagnostic], strictness: Strictness) -> Option<Self> {
        let mut allowed: Vec<String> = errors(diags).map(key).collect();
        allowed.sort();
        allowed.dedup();
        errors(diags).next().map(|d| Self { code: d.code.clone(), message: normalise(&d.message), anchor: anchor_of(source, d), strictness, allowed })
    }

    /// The diagnostic satisfying this signature, if any.
    pub fn find<'d>(&self, source: &str, diags: &'d [Diagnostic]) -> Option<&'d Diagnostic> {
        if !self.allowed.is_empty() && errors(diags).any(|d| !self.allowed.contains(&key(d))) {
            return None;
        }
        errors(diags).find(|d| {
            d.code == self.code
                && match self.strictness {
                    Strictness::Code => self.code.is_some() || normalise(&d.message) == self.message,
                    Strictness::Message => normalise(&d.message) == self.message,
                    Strictness::Strict => normalise(&d.message) == self.message && anchor_of(source, d) == self.anchor,
                }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wh_source::Span;
    fn d(code: &str, msg: &str) -> Diagnostic {
        Diagnostic { level: "error".into(), code: Some(code.into()), message: msg.into(), primary: Some(Span::new(0, 1)), related: vec![] }
    }
    #[test]
    fn strict_rejects_slippage_that_code_accepts() {
        let orig = [d("E0425", "cannot find value `q`")];
        let slipped = [d("E0425", "cannot find value `z`")];
        let strict = Signature::capture("q", &orig, Strictness::Strict).unwrap();
        assert!(strict.find("z", &slipped).is_none());
        let mut loose = Signature::capture("q", &orig, Strictness::Code).unwrap();
        loose.allowed.clear();
        assert!(loose.find("z", &slipped).is_some());
    }
    #[test]
    fn errors_introduced_by_reduction_are_refused() {
        let s = Signature::capture("q", &[d("E0425", "no `q`")], Strictness::Code).unwrap();
        assert!(s.find("q", &[d("E0425", "no `q`"), d("E0308", "mismatched types")]).is_none());
    }
    #[test]
    fn positions_do_not_matter_and_warnings_never_match() {
        let s = Signature::capture("x", &[d("E1", "closure@a.rs:1:2 bad")], Strictness::Message).unwrap();
        assert!(s.find("x", &[d("E1", "closure@a.rs:9:9 bad")]).is_some());
        let mut w = d("E1", "closure@a.rs:1:2 bad");
        w.level = "warning".into();
        assert!(s.find("x", &[w]).is_none());
    }
}
