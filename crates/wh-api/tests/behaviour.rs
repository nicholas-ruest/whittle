//! Black-box promises of the application service.
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use wh_api::{ReduceRequest, Service};
use wh_bundle::Bundle;

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "wh-api-t-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn workspace(&self) -> PathBuf {
        self.0.join("w.json")
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn req(source: &str) -> ReduceRequest {
    serde_json::from_value(serde_json::json!({ "source": source })).unwrap()
}

const SRC: &str = "pub struct Unused;\npub fn f() -> u8 {\n    \"x\"\n}\n";

fn json(b: &Bundle) -> String {
    serde_json::to_string(b).unwrap()
}

#[test]
fn export_import_round_trips_into_a_fresh_service_and_survives_restart() {
    let (a, b) = (TempDir::new(), TempDir::new());
    let src = "pub fn 削除() {}\r\npub fn f() -> u8 {\r\n    r#\"{ \"é\r\n }\"#\r\n}\r\n";
    let made = Service::open(&a.workspace())
        .unwrap()
        .reduce(&req(src))
        .unwrap();
    let s = Service::open(&b.workspace()).unwrap();
    assert_eq!(s.import(&json(&made)).unwrap(), made);
    assert_eq!(
        s.import(&serde_json::to_string_pretty(&made).unwrap())
            .unwrap(),
        made
    );
    drop(s);
    let s = Service::open(&b.workspace()).unwrap();
    assert!(s.restore_warning.is_none());
    assert_eq!(s.current(), Some(made));
}

#[test]
fn same_request_gives_the_same_bundle() {
    let d = TempDir::new();
    let s = Service::open(&d.workspace()).unwrap();
    let src = "// c\npub mod m { pub fn x() {} pub fn y() -> u8 { \"s\" } }\npub fn z() { q(); }\n";
    assert_eq!(s.reduce(&req(src)).unwrap(), s.reduce(&req(src)).unwrap());
}

#[test]
fn refused_and_failed_requests_change_nothing_in_memory_or_on_disk() {
    let d = TempDir::new();
    let s = Service::open(&d.workspace()).unwrap();
    let good = s.reduce(&req(SRC)).unwrap();
    let disk = std::fs::read(d.workspace()).unwrap();
    let huge = format!("pub fn f() -> u8 {{ \"x\" }} //{}", "a".repeat(70_000));
    for bad in [
        "",
        "   ",
        "a\0",
        "pub fn ok() {}",
        huge.as_str(),
        "include!(\"x\");",
        "mod other;",
        "#[path = \"x\"] mod a {}",
        "pub fn f() { \"open }",
    ] {
        let r = s.reduce(&req(bad));
        // The unterminated literal is screened out before compilation.
        assert!(r.is_err(), "accepted {:?}", &bad[..bad.len().min(60)]);
    }
    let mut tampered = good.clone();
    tampered.toolchain.push('x');
    let mut schema = good.clone();
    schema.schema = 2;
    let mut edition = good.clone();
    edition.edition = "2015".into();
    let mut reduction = good.reduction.clone();
    reduction.signature.message = "something else".into();
    let forged = Bundle::new(&good.toolchain, &good.edition, reduction);
    let extra = json(&good).replacen('{', "{\"extra\":1,", 1);
    let oversized = format!("{}{}", json(&good), " ".repeat(8 * 1024 * 1024));
    for bad in [
        String::new(),
        "{}".into(),
        "[".repeat(100_000),
        json(&tampered),
        json(&schema),
        json(&edition),
        json(&forged),
        extra,
        oversized,
    ] {
        assert!(s.import(&bad).is_err());
    }
    assert_eq!(s.current(), Some(good.clone()));
    assert_eq!(std::fs::read(d.workspace()).unwrap(), disk);
    drop(s);
    assert_eq!(Service::open(&d.workspace()).unwrap().current(), Some(good));
}

#[test]
fn failed_save_keeps_the_previous_workspace() {
    let d = TempDir::new();
    let s = Service::open(&d.workspace()).unwrap();
    let good = s.reduce(&req(SRC)).unwrap();
    // A directory where the temporary file goes makes the write fail.
    std::fs::create_dir(d.workspace().with_extension("tmp")).unwrap();
    assert!(s.reduce(&req("pub fn g() { nope(); }\n")).is_err());
    assert_eq!(s.current(), Some(good.clone()));
    drop(s);
    assert_eq!(Service::open(&d.workspace()).unwrap().current(), Some(good));
}

#[test]
fn request_rejects_unknown_fields_and_values() {
    for bad in [
        r#"{}"#,
        r#"{"source":"x","nope":1}"#,
        r#"{"source":"x","edition":"2015"}"#,
        r#"{"source":"x","max_checks":-1}"#,
    ] {
        assert!(serde_json::from_str::<ReduceRequest>(bad).is_err(), "{bad}");
    }
}

/// Every accepted step stores the whole program, so a large program that needs
/// many steps produces an export larger than the import limit.
#[test]
fn an_export_the_service_produced_can_be_imported_again() {
    let n = 220;
    let calls: String = (0..n).map(|i| format!("k{i}(),")).collect();
    let mut src = format!(
        "pub fn f() {{ let _: u8 = ({calls}\"{}\"); }}\n",
        "a".repeat(50_000)
    );
    for i in 0..n {
        src.push_str(&format!("fn k{i}() {{}}\nfn u{i}() {{ f() }}\n"));
    }
    assert!(src.len() <= 64 * 1024);
    let d = TempDir::new();
    let s = Service::open(&d.workspace()).unwrap();
    let made = s.reduce(&req(&src)).unwrap();
    let exported = json(&made);
    let result = s.import(&exported).map(|_| ());
    assert_eq!(
        result,
        Ok(()),
        "input {} bytes, {} steps, export {} bytes",
        src.len(),
        made.reduction.journal.steps().len(),
        exported.len()
    );
}

/// Lints that rustc denies by default are real compile errors for the user.
#[test]
fn a_deny_by_default_error_is_not_reported_as_compiling() {
    let d = TempDir::new();
    let s = Service::open(&d.workspace()).unwrap();
    let r = s.reduce(&req("pub fn f() -> u8 { 255u8 + 1 }\n"));
    assert!(
        r.is_ok(),
        "rustc rejects this program, but: {}",
        r.unwrap_err()
    );
}

#[test]
fn issue_markdown_closes_its_fence_without_a_trailing_newline() {
    let d = TempDir::new();
    let b = Service::open(&d.workspace())
        .unwrap()
        .reduce(&req("pub fn f()->u8{\"\"}"))
        .unwrap();
    let md = b.issue();
    assert!(md.lines().any(|l| l == "```"), "no closing fence:\n{md}");
}

#[test]
fn exported_script_reproduces_the_error() {
    let d = TempDir::new();
    let src = "pub fn f() -> u8 {\n    let s = \"$HOME `x`\nWHITTLE_EOF\n\";\n    s\n}\n";
    let b = Service::open(&d.workspace())
        .unwrap()
        .reduce(&req(src))
        .unwrap();
    std::fs::write(d.0.join("r.sh"), b.script()).unwrap();
    let out = Command::new("sh")
        .arg("r.sh")
        .current_dir(&d.0)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("E0308"));
    assert_eq!(
        std::fs::read_to_string(d.0.join("repro.rs"))
            .unwrap()
            .trim_end(),
        b.reduction.reduced().trim_end()
    );
}
