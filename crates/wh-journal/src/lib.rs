//! Evidence context: append-only, hash-chained accepted steps. The chain detects
//! corruption and careless edits; it is not a signature.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One accepted program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Position; zero is the original.
    pub seq: usize,
    /// Producing pass.
    pub pass: String,
    /// Compilations spent when accepted.
    pub checks: usize,
    /// The program.
    pub source: String,
    /// Chain hash.
    pub hash: String,
}

fn chain(prev: &str, seq: usize, pass: &str, checks: usize, source: &str) -> String {
    let mut h = Sha256::new();
    for part in [prev, &seq.to_string(), pass, &checks.to_string(), source] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The trace aggregate.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Journal {
    steps: Vec<Step>,
}

impl Journal {
    /// Appends an accepted program.
    pub fn record(&mut self, pass: &str, checks: usize, source: &str) {
        let seq = self.steps.len();
        let prev = self.steps.last().map_or("", |s| s.hash.as_str());
        let hash = chain(prev, seq, pass, checks, source);
        self.steps.push(Step { seq, pass: pass.into(), checks, source: source.into(), hash });
    }
    /// All steps.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    /// Recomputes the chain and checks every step shrank.
    pub fn verify(&self) -> Result<(), String> {
        let mut prev = "";
        for (i, s) in self.steps.iter().enumerate() {
            if s.seq != i || chain(prev, i, &s.pass, s.checks, &s.source) != s.hash {
                return Err(format!("trace step {i} does not match its hash"));
            }
            if i > 0 && s.source.len() >= self.steps[i - 1].source.len() {
                return Err(format!("trace step {i} did not shrink the program"));
            }
            prev = &s.hash;
        }
        if self.steps.is_empty() {
            return Err("trace is empty".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tampering_is_detected() {
        let mut j = Journal::default();
        j.record("original", 1, "fn a() {} fn b() {}");
        j.record("items", 2, "fn a() {}");
        assert!(j.verify().is_ok());
        let mut bad = j.clone();
        bad.steps[1].source = "fn z() {}".into();
        assert!(bad.verify().is_err());
        bad = j.clone();
        bad.steps.remove(0);
        assert!(bad.verify().is_err());
        assert!(Journal::default().verify().is_err());
    }
}
