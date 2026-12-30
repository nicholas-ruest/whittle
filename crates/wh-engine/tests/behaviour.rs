//! Black-box promises of `reduce`, checked against a second, independent rustc.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use wh_engine::{reduce, ReduceError, Reduction};
use wh_oracle::{Oracle, OracleError};
use wh_signature::Strictness;
use wh_strategy::Strategy;

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "wh-eng-t-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn compile(source: &str, edition: &str, extra: &[&str]) -> (bool, String) {
    let dir = TempDir::new();
    std::fs::write(dir.0.join("repro.rs"), source).unwrap();
    let out = Command::new("rustc")
        .args([
            "--error-format=json",
            "--emit=metadata",
            "--crate-type=lib",
            "--crate-name=repro",
            "--edition",
            edition,
            "-o",
            "repro.rmeta",
            "repro.rs",
        ])
        .args(extra)
        .current_dir(&dir.0)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

struct Real(&'static str);
impl Oracle for Real {
    fn check(&mut self, source: &str) -> Result<Vec<wh_diag::Diagnostic>, OracleError> {
        Ok(wh_diag::decode(
            &compile(source, self.0, &["--cap-lints=allow"]).1,
        ))
    }
}

/// Errors from a fresh compile without lint capping (what a maintainer sees),
/// as a multiset keyed by code and headline.
fn fresh_errors(source: &str, edition: &str) -> BTreeMap<(String, String), usize> {
    let mut m = BTreeMap::new();
    let diags = wh_diag::decode(&compile(source, edition, &[]).1);
    for d in wh_diag::errors(&diags) {
        // Closure type names embed positions; they are not part of identity.
        let msg = d.message.split("{closure@").next().unwrap().to_string();
        *m.entry((d.code.clone().unwrap_or_default(), msg))
            .or_insert(0) += 1;
    }
    m
}

fn run(src: &str, edition: &'static str, strictness: Strictness) -> Reduction {
    reduce(src, Real(edition), Strategy::Gated, strictness, 1500)
        .unwrap_or_else(|e| panic!("reduce failed: {e}\n{src}"))
}

/// The promises every successful reduction must keep.
fn check_edition(src: &str, edition: &'static str) -> Reduction {
    let r = run(src, edition, Strictness::Strict);
    let out = r.reduced();
    assert_eq!(r.original(), src, "trace does not start at the input");
    assert!(
        out.len() <= src.len(),
        "output grew {} -> {}:\n{out}",
        src.len(),
        out.len()
    );
    r.journal
        .verify()
        .unwrap_or_else(|e| panic!("trace does not verify: {e}"));
    let before = fresh_errors(src, edition);
    let after = fresh_errors(out, edition);
    let code = r.signature.code.clone().unwrap_or_default();
    assert!(
        after.keys().any(|k| k.0 == code),
        "original error {code} lost:\n{out}\n{after:?}"
    );
    for (k, n) in &after {
        let had = before.get(k).copied().unwrap_or(0);
        assert!(
            *n <= had,
            "new error {k:?}: {had} before, {n} after\n--- input\n{src}\n--- output\n{out}"
        );
    }
    r
}

fn check(src: &str) -> Reduction {
    check_edition(src, "2021")
}

fn assert_gone(r: &Reduction, words: &[&str]) {
    for w in words {
        assert!(
            !r.reduced().contains(w),
            "irrelevant `{w}` was not removed:\n{}",
            r.reduced()
        );
    }
}

#[test]
fn unicode_identifiers() {
    let r = check("pub struct Ünused;\npub fn 削除() {}\npub fn größe() -> u8 {\n    let π = \"é€𝄞\";\n    π\n}\n");
    assert_gone(&r, &["Ünused", "削除"]);
}

#[test]
fn raw_strings_with_braces_and_quotes() {
    let r = check("pub const A: &str = r#\"} fn x( { \"#;\npub const B: &str = r##\"\"# }}}\"##;\npub fn f() -> u8 {\n    r#\"{ \" }\"#\n}\npub fn unused() {}\n");
    assert_gone(&r, &["unused", "const A", "const B"]);
}

#[test]
fn multi_line_string_as_the_evidence_is_kept_verbatim() {
    let lit = "\"first  \n\n}  last\"";
    let r = check(&format!(
        "pub fn unused() {{}}\npub fn f() -> u8 {{\n    {lit}\n}}\n"
    ));
    assert!(
        r.reduced().contains(lit),
        "literal altered:\n{}",
        r.reduced()
    );
    assert_gone(&r, &["unused"]);
}

#[test]
fn multi_line_string_whose_lines_each_hold_two_quotes() {
    // Length assertion fails only while the blank line and spaces survive.
    check("pub fn unused() {}\nconst S: &str = \"\\\"  \n\n\\\"\";\nconst _: () = assert!(S.len() == 0, \"len\");\n");
}

#[test]
fn macro_rules_definition_and_use() {
    let r = check("macro_rules! mk {\n    ($n:ident) => {\n        pub fn $n() -> u8 { \"x\" }\n    };\n}\npub struct Unused;\nmk!(boom);\n");
    assert_gone(&r, &["Unused"]);
}

#[test]
fn generic_impl_blocks() {
    let r = check("pub struct W<T: Clone> { v: T }\nimpl<T: Clone> W<T>\nwhere\n    T: Default,\n{\n    pub fn get(&self) -> T { self.v.clone() }\n    pub fn bad(&self) -> u8 { self.v.clone() }\n}\npub trait Tr<const N: usize> { fn t(&self) -> [u8; N]; }\nimpl<const N: usize> Tr<N> for W<u8> { fn t(&self) -> [u8; N] { [0; N] } }\n");
    assert_gone(&r, &["fn get", "trait Tr"]);
}

#[test]
fn several_errors_at_once() {
    check("pub fn a() -> u8 { \"x\" }\npub fn b() { missing(); }\npub fn c() { let v = vec![1]; let w = v; drop(v); }\npub fn d(x: Nope) {}\n");
}

#[test]
fn borrow_error_with_related_spans() {
    let r = check("pub fn unused() {}\npub fn f() {\n    let mut v = vec![1u8];\n    let first = &v[0];\n    v.push(2);\n    let _k = *first;\n}\n");
    assert_gone(&r, &["unused"]);
}

#[test]
fn crlf_line_endings() {
    let r = check("pub struct Unused;\r\npub fn helper() {}\r\npub fn f() -> u8 {\r\n    let a = 1;\r\n    \"x\"\r\n}\r\n");
    assert_gone(&r, &["Unused", "helper"]);
}

#[test]
fn byte_order_mark() {
    let r = check("\u{feff}pub fn unused() {}\npub fn f() -> u8 { \"é\" }\n");
    assert_gone(&r, &["unused"]);
}

#[test]
fn nested_block_comments() {
    let r = check("/* /* { */ \" } */\npub fn unused() {}\n/** doc { */\npub fn f() -> u8 { /* \" */ \"x\" /* { */ }\n/* end */\n");
    assert_gone(&r, &["unused", "/*"]);
}

#[test]
fn editions_2018_and_2024() {
    for e in ["2018", "2024"] {
        let r = check_edition("pub fn unused() {}\npub fn f() -> u8 { \"x\" }\n", e);
        assert_gone(&r, &["unused"]);
    }
}

#[test]
fn line_sensitive_error_is_preserved() {
    check("pub fn a() {}\npub fn b() {}\nconst _: () = assert!(line!() == 0);\n");
}

/// Deleting `b`'s tail expression yields a second "mismatched types".
#[test]
fn reduction_does_not_add_a_second_error_with_the_same_headline() {
    check("fn b() -> String { String::new() }\npub fn a() { let _x: u8 = b(); }\n");
}

/// The closure's printed name contains line:column, which moves on deletion.
#[test]
fn closure_type_in_message_does_not_block_reduction() {
    let r = check("pub fn unused_one() {}\nfn need<T: Copy + std::fmt::Display>(_: T) {}\npub fn f() {\n    need(|| ());\n}\n");
    assert_gone(&r, &["unused_one"]);
}

#[test]
fn same_input_gives_the_same_trace() {
    let src = "// c\npub mod m { pub fn x() {} pub fn y() -> u8 { \"s\" } }\npub struct S { a: u8, b: u8 }\npub fn z() { let a = 1; let b = a; }\n";
    for s in [Strictness::Strict, Strictness::Message, Strictness::Code] {
        let (a, b) = (run(src, "2021", s), run(src, "2021", s));
        assert_eq!(a, b, "{s:?}");
    }
}

#[test]
fn tiny_budgets_still_return_a_valid_result() {
    let src = "pub fn a() {}\npub fn f() -> u8 { \"x\" }\n";
    for budget in [0, 1, 2, 3, 5] {
        let r = reduce(
            src,
            Real("2021"),
            Strategy::Gated,
            Strictness::Strict,
            budget,
        )
        .unwrap();
        assert!(r.checks <= budget.max(2) && r.reduced().len() <= src.len());
        r.journal.verify().unwrap();
        assert!(!fresh_errors(r.reduced(), "2021").is_empty());
    }
}

#[test]
fn inputs_without_an_error_or_out_of_bounds_are_rejected() {
    let go = |s: &str| reduce(s, Real("2021"), Strategy::Gated, Strictness::Strict, 50);
    assert_eq!(go("pub fn ok() {}"), Err(ReduceError::NoError));
    assert_eq!(
        go("fn unused() {}"),
        Err(ReduceError::NoError),
        "warnings are not failures"
    );
    for s in ["", " \r\n\t", "a\0"] {
        assert!(matches!(go(s), Err(ReduceError::Source(_))));
    }
}

#[test]
fn syntax_broken_input_is_handled() {
    for s in [
        "pub fn f( {",
        "pub fn f() { \"abc }",
        "/* open",
        "}}}",
        "pub fn a(){};\npub fn b()->u8{\"\"}",
    ] {
        check(s);
    }
}
