//! Session context: one reduction from original program to verified minimum.
use serde::{Deserialize, Serialize};
use wh_cache::Cached;
use wh_journal::Journal;
use wh_oracle::{Budgeted, Oracle, OracleError};
use wh_signature::{Signature, Strictness};
use wh_source::Span;
use wh_strategy::{search, Judge, Strategy};

/// Why a session failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReduceError {
    /// Intake bounds.
    Source(String),
    /// Nothing to preserve.
    NoError,
    /// Two compilations disagreed.
    Unstable,
    /// Oracle failure.
    Oracle(OracleError),
}

impl std::fmt::Display for ReduceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Source(e) => f.write_str(e),
            Self::NoError => f.write_str(
                "this program compiles without errors, so there is no failure to reduce",
            ),
            Self::Unstable => {
                f.write_str("the compiler gave different errors for the same program")
            }
            Self::Oracle(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for ReduceError {}

/// A completed session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reduction {
    /// The preserved failure.
    pub signature: Signature,
    /// Accepted steps, original first.
    pub journal: Journal,
    /// Real compilations.
    pub checks: usize,
    /// Memo hits.
    pub cache_hits: usize,
    /// Budget ended the search early.
    pub exhausted: bool,
}

impl Reduction {
    /// The original program.
    pub fn original(&self) -> &str {
        self.journal.steps().first().map_or("", |s| &s.source)
    }
    /// The reduced program.
    pub fn reduced(&self) -> &str {
        self.journal.steps().last().map_or("", |s| &s.source)
    }
}

/// Upper bound on source text kept in a trace, so an export can be re-imported.
const MAX_TRACE_BYTES: usize = 2 * 1024 * 1024;

/// 1-based line of the primary span.
fn line_of(source: &str, d: &wh_diag::Diagnostic) -> usize {
    d.primary
        .and_then(|s| source.get(..s.start))
        .map_or(0, |before| before.matches('\n').count() + 1)
}

/// Source ranges the diagnostic points at, primary first.
fn evidence(d: &wh_diag::Diagnostic) -> Vec<Span> {
    d.primary
        .into_iter()
        .chain(d.related.iter().copied())
        .collect()
}

struct Session<O> {
    oracle: Cached<Budgeted<O>>,
    signature: Signature,
    journal: Journal,
    exhausted: bool,
}

impl<O: Oracle> Judge for Session<O> {
    fn judge(&mut self, pass: &'static str, candidate: &str) -> Option<Vec<Span>> {
        if self.exhausted {
            return None;
        }
        match self.oracle.check(candidate) {
            Ok(d) => {
                let found = self.signature.find(candidate, &d)?;
                let anchors = evidence(found);
                self.journal.record(
                    pass,
                    self.oracle.inner().used(),
                    candidate,
                    line_of(candidate, found),
                );
                Some(anchors)
            }
            Err(OracleError::Exhausted) => {
                self.exhausted = true;
                None
            }
            // A candidate that hangs or cannot be judged is not accepted.
            Err(_) => None,
        }
    }
}

/// Runs a session. The original compiles twice to reject unstable failures.
pub fn reduce<O: Oracle>(
    source: &str,
    oracle: O,
    strategy: Strategy,
    strictness: Strictness,
    budget: usize,
) -> Result<Reduction, ReduceError> {
    wh_source::admit(source).map_err(|e| ReduceError::Source(e.to_string()))?;
    let mut budgeted = Budgeted::new(oracle, budget.max(2));
    let first = budgeted.check(source).map_err(ReduceError::Oracle)?;
    let signature = Signature::capture(source, &first, strictness).ok_or(ReduceError::NoError)?;
    let second = budgeted.check(source).map_err(ReduceError::Oracle)?;
    let found = signature
        .find(source, &second)
        .ok_or(ReduceError::Unstable)?;
    let (anchors, line) = (evidence(found), line_of(source, found));
    let mut journal = Journal::default();
    journal.record("original", budgeted.used(), source, line);
    let mut session = Session {
        oracle: Cached::new(budgeted),
        signature,
        journal,
        exhausted: false,
    };
    let names = session
        .signature
        .message
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect::<Vec<_>>();
    search(strategy, source, anchors, &names, &mut session);
    Ok(Reduction {
        checks: session.oracle.inner().used(),
        cache_hits: session.oracle.hits(),
        signature: session.signature,
        journal: session.journal.thinned(MAX_TRACE_BYTES),
        exhausted: session.exhausted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wh_diag::Diagnostic;
    /// Fails while the program still mentions `missing`.
    struct Fake;
    impl Oracle for Fake {
        fn check(&mut self, s: &str) -> Result<Vec<Diagnostic>, OracleError> {
            Ok(s.find("missing")
                .map(|at| Diagnostic {
                    level: "error".into(),
                    code: Some("E0425".into()),
                    message: "cannot find `missing`".into(),
                    primary: Some(Span::new(at, at + 7)),
                    related: vec![],
                })
                .into_iter()
                .collect())
        }
    }
    const SRC: &str = "fn a() {}\nfn b() { missing; }\nfn c() {}\n";
    #[test]
    fn result_still_fails_and_is_smaller() {
        let r = reduce(SRC, Fake, Strategy::Anchored, Strictness::Strict, 200).unwrap();
        assert!(r.reduced().contains("missing") && !r.reduced().contains("fn a"));
        assert!(r.journal.verify().is_ok() && !r.exhausted);
    }
    #[test]
    fn an_unstable_failure_is_refused() {
        struct Once(bool);
        impl Oracle for Once {
            fn check(&mut self, s: &str) -> Result<Vec<Diagnostic>, OracleError> {
                if std::mem::replace(&mut self.0, true) {
                    Ok(vec![])
                } else {
                    Fake.check(s)
                }
            }
        }
        assert_eq!(
            reduce(SRC, Once(false), Strategy::Anchored, Strictness::Strict, 9),
            Err(ReduceError::Unstable)
        );
    }
    #[test]
    fn clean_programs_are_refused_and_budget_is_reported() {
        assert_eq!(
            reduce("fn a() {}", Fake, Strategy::Anchored, Strictness::Strict, 9),
            Err(ReduceError::NoError)
        );
        let r = reduce(SRC, Fake, Strategy::Anchored, Strictness::Strict, 2).unwrap();
        assert!(r.exhausted && r.reduced() == SRC && r.checks == 2);
    }
}
