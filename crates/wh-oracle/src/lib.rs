//! Verification context: the port for "compile this and say what happened".
use wh_diag::Diagnostic;

/// Why a compilation could not be judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OracleError {
    /// Wall-clock bound exceeded.
    Timeout,
    /// Compiler could not run.
    Unavailable(String),
    /// Budget spent.
    Exhausted,
}

impl std::fmt::Display for OracleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => f.write_str("compiler timed out"),
            Self::Unavailable(e) => write!(f, "compiler unavailable: {e}"),
            Self::Exhausted => f.write_str("check budget exhausted"),
        }
    }
}
impl std::error::Error for OracleError {}

/// Compiles and reports diagnostics.
pub trait Oracle {
    /// One compilation.
    fn check(&mut self, source: &str) -> Result<Vec<Diagnostic>, OracleError>;
}

/// Caps the number of real compilations.
pub struct Budgeted<O> {
    inner: O,
    limit: usize,
    used: usize,
}

impl<O: Oracle> Budgeted<O> {
    /// At most `limit` checks.
    pub fn new(inner: O, limit: usize) -> Self {
        Self {
            inner,
            limit,
            used: 0,
        }
    }
    /// Checks performed.
    pub fn used(&self) -> usize {
        self.used
    }
}

impl<O: Oracle> Oracle for Budgeted<O> {
    fn check(&mut self, source: &str) -> Result<Vec<Diagnostic>, OracleError> {
        if self.used >= self.limit {
            return Err(OracleError::Exhausted);
        }
        self.used += 1;
        self.inner.check(source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Clean;
    impl Oracle for Clean {
        fn check(&mut self, _: &str) -> Result<Vec<Diagnostic>, OracleError> {
            Ok(vec![])
        }
    }
    #[test]
    fn budget_is_a_hard_cap() {
        let mut b = Budgeted::new(Clean, 2);
        assert!(b.check("a").is_ok() && b.check("b").is_ok());
        assert_eq!(b.check("c"), Err(OracleError::Exhausted));
        assert_eq!(b.used(), 2);
    }
}
