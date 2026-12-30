//! Verification memo: identical candidates compile once.
use std::collections::HashMap;
use wh_diag::Diagnostic;
use wh_oracle::{Oracle, OracleError};

/// Caches successful observations by SHA-256.
pub struct Cached<O> {
    inner: O,
    seen: HashMap<String, Vec<Diagnostic>>,
    hits: usize,
}

impl<O: Oracle> Cached<O> {
    /// Wraps an oracle.
    pub fn new(inner: O) -> Self {
        Self {
            inner,
            seen: HashMap::new(),
            hits: 0,
        }
    }
    /// Lookups answered from memory.
    pub fn hits(&self) -> usize {
        self.hits
    }
    /// Wrapped oracle.
    pub fn inner(&self) -> &O {
        &self.inner
    }
}

impl<O: Oracle> Oracle for Cached<O> {
    fn check(&mut self, source: &str) -> Result<Vec<Diagnostic>, OracleError> {
        let key = wh_source::digest(source);
        if let Some(d) = self.seen.get(&key) {
            self.hits += 1;
            return Ok(d.clone());
        }
        let d = self.inner.check(source)?;
        self.seen.insert(key, d.clone());
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Flaky(usize);
    impl Oracle for Flaky {
        fn check(&mut self, _: &str) -> Result<Vec<Diagnostic>, OracleError> {
            self.0 += 1;
            if self.0 == 1 {
                Err(OracleError::Timeout)
            } else {
                Ok(vec![])
            }
        }
    }
    #[test]
    fn errors_are_not_memoised() {
        let mut c = Cached::new(Flaky(0));
        assert!(c.check("a").is_err());
        assert!(c.check("a").is_ok());
        assert!(c.check("a").is_ok());
        assert_eq!((c.hits(), c.inner().0), (1, 2));
    }
}
