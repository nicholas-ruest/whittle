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
    /// 1-based line of the preserved error in this program; 0 if unknown.
    pub line: usize,
    /// Chain hash.
    pub hash: String,
}

fn chain(prev: &str, seq: usize, pass: &str, checks: usize, source: &str, line: usize) -> String {
    let mut h = Sha256::new();
    for part in [
        prev,
        &seq.to_string(),
        pass,
        &checks.to_string(),
        source,
        &line.to_string(),
    ] {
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
    pub fn record(&mut self, pass: &str, checks: usize, source: &str, line: usize) {
        let seq = self.steps.len();
        let prev = self.steps.last().map_or("", |s| s.hash.as_str());
        let hash = chain(prev, seq, pass, checks, source, line);
        self.steps.push(Step {
            seq,
            pass: pass.into(),
            checks,
            source: source.into(),
            line,
            hash,
        });
    }
    /// Drops intermediate steps, evenly, until stored source fits `max_bytes`.
    /// The original and the result are always kept.
    pub fn thinned(self, max_bytes: usize) -> Self {
        let mut steps = self.steps;
        while steps.len() > 2 && steps.iter().map(|s| s.source.len()).sum::<usize>() > max_bytes {
            let last = steps.len() - 1;
            let mut i = 0;
            steps.retain(|_| {
                let keep = i == 0 || i == last || i % 2 == 0;
                i += 1;
                keep
            });
        }
        let mut out = Self::default();
        for s in steps {
            out.record(&s.pass, s.checks, &s.source, s.line);
        }
        out
    }
    /// All steps.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    /// Recomputes the chain and checks every step shrank.
    pub fn verify(&self) -> Result<(), String> {
        let mut prev = "";
        for (i, s) in self.steps.iter().enumerate() {
            if s.seq != i || chain(prev, i, &s.pass, s.checks, &s.source, s.line) != s.hash {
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
    fn thinning_keeps_both_ends_and_a_valid_chain() {
        let mut j = Journal::default();
        for n in (1..=9).rev() {
            j.record("items", n, &"x".repeat(n * 10), 1);
        }
        let t = j.thinned(200);
        assert!(t.verify().is_ok() && t.steps().len() < 9);
        assert_eq!(
            (
                t.steps()[0].source.len(),
                t.steps().last().unwrap().source.len()
            ),
            (90, 10)
        );
    }
    #[test]
    fn tampering_is_detected() {
        let mut j = Journal::default();
        j.record("original", 1, "fn a() {} fn b() {}", 1);
        j.record("items", 2, "fn a() {}", 1);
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
