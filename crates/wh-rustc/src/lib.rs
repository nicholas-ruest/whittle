//! Anti-corruption adapter around the installed Rust compiler.
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use wh_diag::{decode, Diagnostic};
use wh_oracle::{Oracle, OracleError};

/// Language edition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edition {
    /// Rust 2018.
    #[serde(rename = "2018")]
    E2018,
    /// Rust 2021.
    #[default]
    #[serde(rename = "2021")]
    E2021,
    /// Rust 2024.
    #[serde(rename = "2024")]
    E2024,
}

impl Edition {
    /// Compiler flag value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::E2018 => "2018",
            Self::E2021 => "2021",
            Self::E2024 => "2024",
        }
    }
}

/// A located compiler, invoked directly so it can run with an empty environment.
#[derive(Clone, Debug)]
pub struct Toolchain {
    binary: PathBuf,
    /// `rustc -V` line.
    pub version: String,
}

fn run_text(cmd: &mut Command) -> Result<String, OracleError> {
    let o = cmd
        .output()
        .map_err(|e| OracleError::Unavailable(e.to_string()))?;
    if !o.status.success() {
        return Err(OracleError::Unavailable("rustc query failed".into()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

impl Toolchain {
    /// The toolchain `rustc` on PATH resolves to.
    pub fn discover() -> Result<Self, OracleError> {
        let root = run_text(Command::new("rustc").args(["--print", "sysroot"]))?;
        let binary = PathBuf::from(root).join("bin/rustc");
        let version = run_text(Command::new(&binary).arg("-V"))?;
        Ok(Self { binary, version })
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Type-checks a single-file library crate in its own private directory.
pub struct RustcOracle {
    toolchain: Toolchain,
    edition: Edition,
    timeout: Duration,
    dir: PathBuf,
}

impl RustcOracle {
    /// Creates a fresh working directory, so no state is shared between sessions.
    pub fn new(
        toolchain: Toolchain,
        edition: Edition,
        timeout: Duration,
    ) -> Result<Self, OracleError> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let dir = std::env::temp_dir().join(format!("whittle-{}-{n}-{nanos}", std::process::id()));
        std::fs::create_dir(&dir).map_err(|e| OracleError::Unavailable(e.to_string()))?;
        Ok(Self {
            toolchain,
            edition,
            timeout,
            dir,
        })
    }
}

impl Drop for RustcOracle {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Oracle for RustcOracle {
    fn check(&mut self, source: &str) -> Result<Vec<Diagnostic>, OracleError> {
        let io = |e: std::io::Error| OracleError::Unavailable(e.to_string());
        std::fs::write(self.dir.join("repro.rs"), source).map_err(io)?;
        let mut child = Command::new(&self.toolchain.binary)
            .args([
                "--error-format=json",
                "--emit=metadata",
                "--crate-type=lib",
                "--crate-name=repro",
                "--edition",
                self.edition.as_str(),
                "-o",
                "repro.mir",
                "repro.rs",
            ])
            .current_dir(&self.dir)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(io)?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| OracleError::Unavailable("no stderr".into()))?;
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stderr.take(4 << 20).read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        });
        let deadline = Instant::now() + self.timeout;
        let status = loop {
            if let Some(s) = child.try_wait().map_err(io)? {
                break s;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(OracleError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(3));
        };
        let out = reader
            .join()
            .map_err(|_| OracleError::Unavailable("stderr reader failed".into()))?;
        let diags = decode(&out);
        if !status.success() && wh_diag::errors(&diags).next().is_none() {
            return Err(OracleError::Unavailable(
                "compiler failed without a diagnostic".into(),
            ));
        }
        Ok(diags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn oracle(timeout: Duration) -> RustcOracle {
        RustcOracle::new(Toolchain::discover().unwrap(), Edition::E2021, timeout).unwrap()
    }
    #[test]
    fn real_compiler_reports_code_and_span() {
        let d = oracle(Duration::from_secs(20))
            .check("pub fn f() -> u8 { \"x\" }")
            .unwrap();
        assert_eq!(d[0].code.as_deref(), Some("E0308"));
        assert!(d[0].primary.is_some());
    }
    #[test]
    fn clean_program_has_no_errors() {
        assert_eq!(
            wh_diag::errors(
                &oracle(Duration::from_secs(20))
                    .check("pub fn f() {}")
                    .unwrap()
            )
            .count(),
            0
        );
    }
    #[test]
    fn timeout_is_enforced() {
        assert_eq!(
            oracle(Duration::ZERO).check("pub fn f() {}"),
            Err(OracleError::Timeout)
        );
    }
}
