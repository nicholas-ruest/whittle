//! Transformation values: a candidate is a set of non-overlapping edits.
use wh_source::Span;

/// Replace a range with text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// Range.
    pub span: Span,
    /// Replacement, empty to delete.
    pub with: String,
}

impl Edit {
    /// A deletion.
    pub fn delete(span: Span) -> Self {
        Self {
            span,
            with: String::new(),
        }
    }
}

/// Applies edits. A nested edit is subsumed by its container; partial overlap,
/// out-of-range or non-boundary spans yield `None`.
pub fn apply(text: &str, edits: &[Edit]) -> Option<String> {
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| (e.span.start, std::cmp::Reverse(e.span.end)));
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut last: Option<Span> = None;
    for e in sorted {
        if let Some(prev) = last {
            if prev.contains(e.span) {
                continue;
            }
            if prev.overlaps(e.span) {
                return None;
            }
        }
        out.push_str(text.get(at..e.span.start)?);
        out.push_str(&e.with);
        at = e.span.end;
        last = Some(e.span);
    }
    out.push_str(text.get(at..)?);
    Some(tidy(&out))
}

/// Drops blank lines and trailing spaces left by deletions. Files that may hold
/// multi-line literals are left untouched.
pub fn tidy(text: &str) -> String {
    if text.lines().any(|l| l.matches('"').count() % 2 == 1) {
        return text.to_string();
    }
    let mut out = String::new();
    for l in text.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        out.push_str(l);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_is_subsumed_partial_is_refused() {
        let t = "abcdef";
        assert_eq!(
            apply(
                t,
                &[Edit::delete(Span::new(1, 5)), Edit::delete(Span::new(2, 3))]
            )
            .unwrap(),
            "af\n"
        );
        assert!(apply(
            t,
            &[Edit::delete(Span::new(0, 3)), Edit::delete(Span::new(2, 4))]
        )
        .is_none());
        assert!(apply(t, &[Edit::delete(Span::new(0, 99))]).is_none());
    }
    #[test]
    fn multiline_strings_are_preserved() {
        assert_eq!(tidy("let s = \"a\n\nb\";"), "let s = \"a\n\nb\";");
    }
}
