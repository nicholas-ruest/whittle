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
    /// One entry per original error, duplicates kept. A candidate may not
    /// raise more of any entry, so reduction cannot add noise.
    #[serde(default)]
    pub allowed: Vec<String>,
}

/// What counts as "the same error" among the others, following the policy.
fn key(d: &Diagnostic, strictness: Strictness) -> String {
    match (&d.code, strictness) {
        (Some(code), Strictness::Code) => code.clone(),
        (code, _) => format!(
            "{} {}",
            code.as_deref().unwrap_or("-"),
            normalise(&d.message)
        ),
    }
}

fn adds_errors(diags: &[Diagnostic], allowed: &[String], strictness: Strictness) -> bool {
    let mut left = allowed.to_vec();
    errors(diags).any(|d| {
        let k = key(d, strictness);
        match left.iter().position(|a| *a == k) {
            Some(i) => {
                left.swap_remove(i);
                false
            }
            None => true,
        }
    })
}

fn normalise(m: &str) -> String {
    // Closure and async types embed `@file.rs:3:5: 3:9}`, which moves as code
    // shrinks. Drop everything from `@` to the closing brace.
    let mut out = String::new();
    let mut rest = m;
    while let Some(at) = rest.find('@') {
        match rest[at..].find('}') {
            Some(end) if rest[at..at + end].contains(".rs:") => {
                out.push_str(&rest[..at]);
                rest = &rest[at + end..];
            }
            _ => {
                out.push_str(&rest[..=at]);
                rest = &rest[at + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn anchor_of(source: &str, d: &Diagnostic) -> String {
    d.primary
        .and_then(|s| source.get(s.start..s.end))
        .map_or_else(String::new, |t| {
            t.split_whitespace().collect::<Vec<_>>().join(" ")
        })
}

impl Signature {
    /// Captures the first error.
    pub fn capture(source: &str, diags: &[Diagnostic], strictness: Strictness) -> Option<Self> {
        let mut allowed: Vec<String> = errors(diags).map(|d| key(d, strictness)).collect();
        allowed.sort();
        errors(diags).next().map(|d| Self {
            code: d.code.clone(),
            message: normalise(&d.message),
            anchor: anchor_of(source, d),
            strictness,
            allowed,
        })
    }

    /// The diagnostic satisfying this signature, if any.
    pub fn find<'d>(&self, source: &str, diags: &'d [Diagnostic]) -> Option<&'d Diagnostic> {
        if !self.allowed.is_empty() && adds_errors(diags, &self.allowed, self.strictness) {
            return None;
        }
        errors(diags).find(|d| {
            d.code == self.code
                && match self.strictness {
                    Strictness::Code => {
                        self.code.is_some() || normalise(&d.message) == self.message
                    }
                    Strictness::Message => normalise(&d.message) == self.message,
                    Strictness::Strict => {
                        normalise(&d.message) == self.message && anchor_of(source, d) == self.anchor
                    }
                }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wh_source::Span;
    fn d(code: &str, msg: &str) -> Diagnostic {
        Diagnostic {
            level: "error".into(),
            code: Some(code.into()),
            message: msg.into(),
            primary: Some(Span::new(0, 1)),
            related: vec![],
        }
    }
    #[test]
    fn strict_rejects_slippage_that_code_accepts() {
        let orig = [d("E0425", "cannot find value `q`")];
        let slipped = [d("E0425", "cannot find value `z`")];
        let strict = Signature::capture("q", &orig, Strictness::Strict).unwrap();
        assert!(strict.find("z", &slipped).is_none());
        let loose = Signature::capture("q", &orig, Strictness::Code).unwrap();
        assert!(loose.find("z", &slipped).is_some());
    }
    #[test]
    fn errors_introduced_by_reduction_are_refused() {
        let s = Signature::capture("q", &[d("E0425", "no `q`")], Strictness::Code).unwrap();
        assert!(s
            .find("q", &[d("E0425", "no `q`"), d("E0308", "mismatched types")])
            .is_none());
    }
    #[test]
    fn a_second_error_with_the_same_headline_is_refused() {
        let one = [d("E0308", "mismatched types")];
        let s = Signature::capture("q", &one, Strictness::Strict).unwrap();
        assert!(s.find("q", &[one[0].clone(), one[0].clone()]).is_none());
    }
    #[test]
    fn positions_do_not_matter_and_warnings_never_match() {
        let s = Signature::capture(
            "x",
            &[d("E1", "{closure@a.rs:1:2: 1:5} bad")],
            Strictness::Message,
        )
        .unwrap();
        assert!(s
            .find("x", &[d("E1", "{closure@a.rs:9:9: 9:12} bad")])
            .is_some());
        let mut w = d("E1", "{closure@a.rs:1:2: 1:5} bad");
        w.level = "warning".into();
        assert!(s.find("x", &[w]).is_none());
    }
}
