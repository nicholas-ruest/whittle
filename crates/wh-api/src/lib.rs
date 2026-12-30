//! Application service: the only place the accepted workspace changes.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;
use wh_bundle::Bundle;
use wh_engine::reduce;
use wh_oracle::Oracle;
use wh_rustc::{Edition, RustcOracle, Toolchain};
use wh_signature::{Signature, Strictness};
use wh_store::Store;
use wh_strategy::Strategy;

/// Hard cap per request.
pub const MAX_CHECKS: usize = 3000;

/// A reduction request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReduceRequest {
    /// Failing program.
    pub source: String,
    /// Edition.
    #[serde(default)]
    pub edition: Edition,
    /// Match policy.
    #[serde(default)]
    pub strictness: Strictness,
    /// Compilation budget.
    #[serde(default)]
    pub max_checks: Option<usize>,
}

/// Service over one compiler and one workspace.
pub struct Service {
    toolchain: Toolchain,
    store: Store,
    state: Mutex<Option<Bundle>>,
    /// Problem found while restoring.
    pub restore_warning: Option<String>,
}

impl Service {
    /// Restores the workspace; a corrupt file is moved aside, not overwritten.
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        let toolchain = Toolchain::discover().map_err(|e| e.to_string())?;
        let store = Store::at(path);
        let (state, restore_warning) = match store.load::<Bundle>() {
            Ok(Some(b)) => match b.verify() {
                Ok(()) => (Some(b), None),
                Err(e) => (None, Some(e)),
            },
            Ok(None) => (None, None),
            Err(e) => (None, Some(e)),
        };
        if restore_warning.is_some() {
            std::fs::rename(path, path.with_extension("rejected")).map_err(|e| e.to_string())?;
        }
        Ok(Self {
            toolchain,
            store,
            state: Mutex::new(state),
            restore_warning,
        })
    }

    /// Compiler in use.
    pub fn toolchain(&self) -> &str {
        &self.toolchain.version
    }

    /// Last accepted workspace.
    pub fn current(&self) -> Option<Bundle> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn oracle(&self, edition: Edition) -> Result<RustcOracle, String> {
        RustcOracle::new(self.toolchain.clone(), edition, Duration::from_secs(10))
            .map_err(|e| e.to_string())
    }

    fn accept(&self, bundle: Bundle) -> Result<Bundle, String> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.store.save(&bundle)?;
        *state = Some(bundle.clone());
        Ok(bundle)
    }

    /// Screens, reduces and persists. Any failure leaves the workspace alone.
    pub fn reduce(&self, req: &ReduceRequest) -> Result<Bundle, String> {
        wh_source::admit(&req.source).map_err(|e| e.to_string())?;
        let refused = wh_screen::screen(&req.source);
        if !refused.is_empty() {
            return Err(format!("refused: {}", refused.join("; ")));
        }
        let budget = req.max_checks.unwrap_or(1500).min(MAX_CHECKS);
        let r = reduce(
            &req.source,
            self.oracle(req.edition)?,
            Strategy::Gated,
            req.strictness,
            budget,
        )
        .map_err(|e| e.to_string())?;
        self.accept(Bundle::new(
            &self.toolchain.version,
            req.edition.as_str(),
            r,
        ))
    }

    /// Imports only after screening every step and recompiling both ends.
    pub fn import(&self, json: &str) -> Result<Bundle, String> {
        let b = Bundle::parse(json)?;
        let edition: Edition = serde_json::from_value(serde_json::Value::String(b.edition.clone()))
            .map_err(|e| e.to_string())?;
        if b.reduction
            .journal
            .steps()
            .iter()
            .any(|s| !wh_screen::screen(&s.source).is_empty())
        {
            return Err("refused: bundle contains code that reads files or loads code".into());
        }
        let mut oracle = self.oracle(edition)?;
        for source in [b.reduction.original(), b.reduction.reduced()] {
            let d = oracle.check(source).map_err(|e| e.to_string())?;
            let sig: &Signature = &b.reduction.signature;
            if sig.find(source, &d).is_none() {
                return Err(format!(
                    "this compiler ({}) does not reproduce the recorded error",
                    self.toolchain.version
                ));
            }
        }
        self.accept(b)
    }
}

/// Response body wrapper.
#[derive(Debug, Serialize)]
pub struct State {
    /// Compiler version.
    pub toolchain: String,
    /// Restore problem.
    pub warning: Option<String>,
    /// Accepted workspace.
    pub accepted: Option<Bundle>,
}

impl Service {
    /// Snapshot for clients.
    pub fn state(&self) -> State {
        State {
            toolchain: self.toolchain.version.clone(),
            warning: self.restore_warning.clone(),
            accepted: self.current(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn req(source: &str) -> ReduceRequest {
        ReduceRequest {
            source: source.into(),
            edition: Edition::E2021,
            strictness: Strictness::Strict,
            max_checks: None,
        }
    }
    const SRC: &str = "pub struct Unused;\npub fn helper() {}\npub fn f() -> u8 {\n    let a = 1;\n    \"x\"\n}\n";
    #[test]
    fn reduce_reject_restart_and_import() {
        let dir = std::env::temp_dir().join(format!("wh-api-{}", std::process::id()));
        let path = dir.join("w.json");
        let s = Service::open(&path).unwrap();
        let ok = s.reduce(&req(SRC)).unwrap();
        assert!(!ok.reduction.reduced().contains("helper"));
        for bad in [
            "pub fn ok() {}",
            "const X: &str = include_str!(\"/etc/hosts\");",
            "",
        ] {
            assert!(s.reduce(&req(bad)).is_err());
            assert_eq!(s.current().unwrap(), ok);
        }
        assert!(s.import(&serde_json::to_string(&ok).unwrap()).is_ok());
        let mut forged = ok.clone();
        forged.reduction.signature.code = Some("E9999".into());
        // Re-sealed, so only recompiling can expose it.
        let forged = Bundle::new(&forged.toolchain, &forged.edition, forged.reduction);
        assert!(s.import(&serde_json::to_string(&forged).unwrap()).is_err());
        drop(s);
        assert_eq!(Service::open(&path).unwrap().state().accepted.unwrap(), ok);
        std::fs::write(&path, "garbage").unwrap();
        let s = Service::open(&path).unwrap();
        assert!(s.current().is_none() && s.restore_warning.is_some());
        assert!(path.with_extension("rejected").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
