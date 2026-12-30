//! Publication context: the portable reproducer a maintainer receives.
use serde::{Deserialize, Serialize};
use wh_engine::Reduction;

/// Import bound.
pub const MAX_BUNDLE_BYTES: usize = 8 * 1024 * 1024;

/// Self-describing export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// Format version.
    pub schema: u32,
    /// `rustc -V` that judged the steps.
    pub toolchain: String,
    /// Edition.
    pub edition: String,
    /// Reduction and trace.
    pub reduction: Reduction,
    /// SHA-256 over every other field. Detects edits; it is not a signature.
    pub seal: String,
}

impl Bundle {
    /// Wraps a finished reduction.
    pub fn new(toolchain: &str, edition: &str, reduction: Reduction) -> Self {
        let mut b = Self {
            schema: 1,
            toolchain: toolchain.into(),
            edition: edition.into(),
            reduction,
            seal: String::new(),
        };
        b.seal = b.digest();
        b
    }

    fn digest(&self) -> String {
        let body =
            serde_json::to_string(&(self.schema, &self.toolchain, &self.edition, &self.reduction))
                .unwrap_or_default();
        wh_source::digest(&body)
    }

    /// Parses and checks internal consistency. It does not recompile.
    pub fn parse(json: &str) -> Result<Self, String> {
        if json.len() > MAX_BUNDLE_BYTES {
            return Err("bundle exceeds 8 MiB".into());
        }
        let b: Self =
            serde_json::from_str(json).map_err(|e| format!("not a Whittle bundle: {e}"))?;
        if b.schema != 1 {
            return Err(format!("unknown bundle schema {}", b.schema));
        }
        if !matches!(b.edition.as_str(), "2018" | "2021" | "2024") {
            return Err("unknown edition".into());
        }
        b.verify()?;
        for s in b.reduction.journal.steps() {
            wh_source::admit(&s.source).map_err(|e| e.to_string())?;
        }
        Ok(b)
    }

    /// Checks the trace chain and the seal.
    pub fn verify(&self) -> Result<(), String> {
        self.reduction.journal.verify()?;
        if self.seal != self.digest() {
            return Err("bundle contents do not match their seal hash".into());
        }
        Ok(())
    }

    /// Shell script that writes the program and compiles it.
    pub fn script(&self) -> String {
        let src = self.reduction.reduced();
        let mut tag = String::from("WHITTLE_EOF");
        while src.lines().any(|l| l == tag) {
            tag.push('_');
        }
        let nl = if src.ends_with('\n') { "" } else { "\n" };
        format!("#!/bin/sh\n# Expected: {}\ncat > repro.rs <<'{tag}'\n{src}{nl}{tag}\nrustc --edition {} --crate-type lib --emit=mir repro.rs\n", self.reduction.signature.code.as_deref().unwrap_or("an error"), self.edition)
    }

    /// Markdown ready for an issue.
    pub fn issue(&self) -> String {
        let r = &self.reduction;
        let src = r.reduced();
        let nl = if src.ends_with('\n') { "" } else { "\n" };
        let mut fence = String::from("```");
        while src.contains(&fence) {
            fence.push('`');
        }
        format!(
            "### Reduced reproducer\n\n{fence}rust\n{src}{nl}{fence}\n\n**Error:** `{}` {}\n\n**Compiler:** {} (edition {})\n\n<sub>Reduced from {} to {} bytes with Whittle in {} compilations{}. Match policy: {:?}.</sub>\n",
            r.signature.code.as_deref().unwrap_or("(no code)"),
            r.signature.message,
            self.toolchain,
            self.edition,
            r.original().len(),
            src.len(),
            r.checks,
            if r.exhausted { " (budget reached before convergence)" } else { "" },
            r.signature.strictness,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wh_journal::Journal;
    use wh_signature::{Signature, Strictness};
    fn sample(src: &str) -> Bundle {
        let mut journal = Journal::default();
        journal.record("original", 2, src, 1);
        let signature = Signature {
            code: Some("E0001".into()),
            message: "m".into(),
            anchor: "a".into(),
            strictness: Strictness::Strict,
            allowed: vec![],
        };
        Bundle::new(
            "rustc t",
            "2021",
            Reduction {
                signature,
                journal,
                checks: 2,
                cache_hits: 0,
                exhausted: false,
            },
        )
    }
    #[test]
    fn export_import_round_trips_and_rejects_tampering() {
        let b = sample("fn a() {}\n");
        let j = serde_json::to_string(&b).unwrap();
        assert_eq!(Bundle::parse(&j).unwrap(), b);
        assert!(Bundle::parse(&j.replace("fn a()", "fn z()")).is_err());
        assert!(Bundle::parse(&j.replace("E0001", "E0002"))
            .unwrap_err()
            .contains("seal"));
        assert!(Bundle::parse(&j.replace("\"schema\":1", "\"schema\":2")).is_err());
        assert!(Bundle::parse("{}").is_err());
    }
    #[test]
    fn script_and_markdown_delimiters_cannot_be_closed_by_source() {
        let b = sample("WHITTLE_EOF\n// ```\n");
        assert!(b.script().contains("<<'WHITTLE_EOF_'"));
        assert!(b.issue().contains("````rust"));
    }
}
