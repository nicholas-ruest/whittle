//! Presentation core shared with the browser: bundle validation, line diffs,
//! replay view models and intake screening. All semantics stay in Rust.
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wh_bundle::Bundle;

/// Whether a line survived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    /// In both programs.
    Kept,
    /// Only in the original.
    Removed,
    /// Only in the later program.
    Added,
}

/// One diff row.
#[derive(Debug, Serialize)]
pub struct Row {
    /// Line number in the original.
    pub before: Option<usize>,
    /// Line number in the later program.
    pub after: Option<usize>,
    /// Fate.
    pub mark: Mark,
    /// Text.
    pub text: String,
    /// Holds the preserved error.
    pub anchor: bool,
}

/// Longest-common-subsequence line diff. Inputs are bounded by intake to
/// 64 KiB, so the table is at most a few million cells for realistic files.
pub fn diff(a: &str, b: &str) -> Vec<Row> {
    let x: Vec<&str> = a.lines().collect();
    let y: Vec<&str> = b.lines().collect();
    let row = |before: Option<usize>, after: Option<usize>, mark, text: &str| Row {
        before,
        after,
        mark,
        text: text.into(),
        anchor: false,
    };
    if x.len().saturating_mul(y.len()) > 4_000_000 {
        return x
            .iter()
            .enumerate()
            .map(|(i, l)| row(Some(i + 1), None, Mark::Removed, l))
            .chain(
                y.iter()
                    .enumerate()
                    .map(|(j, l)| row(None, Some(j + 1), Mark::Added, l)),
            )
            .collect();
    }
    let w = y.len() + 1;
    let mut t = vec![0u32; (x.len() + 1) * w];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            t[i * w + j] = if x[i] == y[j] {
                t[(i + 1) * w + j + 1] + 1
            } else {
                t[(i + 1) * w + j].max(t[i * w + j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < x.len() || j < y.len() {
        if i < x.len() && j < y.len() && x[i] == y[j] {
            out.push(row(Some(i + 1), Some(j + 1), Mark::Kept, x[i]));
            i += 1;
            j += 1;
        } else if i < x.len() && (j == y.len() || t[(i + 1) * w + j] >= t[i * w + j + 1]) {
            out.push(row(Some(i + 1), None, Mark::Removed, x[i]));
            i += 1;
        } else {
            out.push(row(None, Some(j + 1), Mark::Added, y[j]));
            j += 1;
        }
    }
    out
}

#[derive(Serialize)]
struct StepView {
    pass: String,
    checks: usize,
    bytes: usize,
    lines: usize,
}

#[derive(Serialize)]
struct Summary {
    toolchain: String,
    edition: String,
    code: Option<String>,
    message: String,
    anchor: String,
    policy: String,
    checks: usize,
    exhausted: bool,
    steps: Vec<StepView>,
    issue: String,
    script: String,
}

#[derive(Serialize)]
struct View {
    rows: Vec<Row>,
    bytes: usize,
    removed_lines: usize,
}

fn summary_of(b: &Bundle) -> Summary {
    let r = &b.reduction;
    Summary {
        toolchain: b.toolchain.clone(),
        edition: b.edition.clone(),
        code: r.signature.code.clone(),
        message: r.signature.message.clone(),
        anchor: r.signature.anchor.clone(),
        policy: format!("{:?}", r.signature.strictness),
        checks: r.checks,
        exhausted: r.exhausted,
        steps: r
            .journal
            .steps()
            .iter()
            .map(|s| StepView {
                pass: s.pass.clone(),
                checks: s.checks,
                bytes: s.source.len(),
                lines: s.source.lines().count(),
            })
            .collect(),
        issue: b.issue(),
        script: b.script(),
    }
}

fn view_of(b: &Bundle, step: usize) -> Result<View, String> {
    let s = b
        .reduction
        .journal
        .steps()
        .get(step)
        .ok_or("no such step")?;
    let mut rows = diff(b.reduction.original(), &s.source);
    // The compiler's own line for this step, not a text search.
    if let Some(row) = rows.iter_mut().find(|r| r.after == Some(s.line)) {
        row.anchor = true;
    }
    let removed_lines = rows.iter().filter(|r| r.mark == Mark::Removed).count();
    Ok(View {
        bytes: s.source.len(),
        removed_lines,
        rows,
    })
}

fn to_json<T: Serialize>(v: &T) -> Result<String, JsError> {
    serde_json::to_string(v).map_err(|e| JsError::new(&e.to_string()))
}

fn parse(json: &str) -> Result<Bundle, JsError> {
    Bundle::parse(json).map_err(|e| JsError::new(&e))
}

/// Validates a bundle and summarises it.
#[wasm_bindgen]
pub fn summary(bundle: &str) -> Result<String, JsError> {
    to_json(&summary_of(&parse(bundle)?))
}

/// Diff of the original against one step.
#[wasm_bindgen]
pub fn view(bundle: &str, step: usize) -> Result<String, JsError> {
    to_json(&view_of(&parse(bundle)?, step).map_err(|e| JsError::new(&e))?)
}

/// Intake refusals for a program.
#[wasm_bindgen]
pub fn refusals(source: &str) -> Result<String, JsError> {
    let mut out = wh_screen::screen(source);
    if let Err(e) = wh_source::admit(source) {
        out.insert(0, e.to_string());
    }
    to_json(&out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wh_engine_types::sample;
    mod wh_engine_types {
        use wh_bundle::Bundle;
        use wh_journal::Journal;
        pub fn sample() -> Bundle {
            let mut j = Journal::default();
            j.record("original", 2, "fn a() {}\nfn b() {\n    bad(1);\n}\n", 3);
            j.record("items", 3, "fn b() {\n    bad(1);\n}\n", 2);
            let reduction = serde_json::from_value(serde_json::json!({"signature":{"code":"E0425","message":"m","anchor":"bad","strictness":"strict"},"journal":j,"checks":3,"cache_hits":0,"exhausted":false})).unwrap();
            let json = serde_json::to_string(&Bundle::new("t", "2021", reduction)).unwrap();
            Bundle::parse(&json).unwrap()
        }
    }
    #[test]
    fn diff_marks_removed_and_anchor() {
        let v = view_of(&sample(), 1).unwrap();
        assert_eq!(v.removed_lines, 1);
        assert_eq!(v.rows.iter().filter(|r| r.anchor).count(), 1);
        assert!(view_of(&sample(), 9).is_err());
        assert_eq!(summary_of(&sample()).steps.len(), 2);
    }
    #[test]
    fn replacement_shows_both_sides() {
        let marks: Vec<Mark> = diff("a\nb\n", "a\nc\n").iter().map(|r| r.mark).collect();
        assert_eq!(marks, vec![Mark::Kept, Mark::Removed, Mark::Added]);
    }
}
