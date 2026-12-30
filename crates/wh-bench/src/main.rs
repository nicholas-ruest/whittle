//! Held-out ablation (`bench`) and real demo recordings (`samples`).
use std::time::Duration;
use wh_engine::{reduce, Reduction};
use wh_oracle::Oracle;
use wh_rustc::{Edition, RustcOracle, Toolchain};
use wh_signature::Strictness;
use wh_strategy::Strategy;

mod corpus;

fn oracle(t: &Toolchain) -> Result<RustcOracle, String> {
    RustcOracle::new(t.clone(), Edition::E2021, Duration::from_secs(20)).map_err(|e| e.to_string())
}

fn run(t: &Toolchain, src: &str, strategy: Strategy) -> Result<Reduction, String> {
    let r =
        reduce(src, oracle(t)?, strategy, Strictness::Strict, 4000).map_err(|e| e.to_string())?;
    // Independent confirmation with a second, fresh compiler session.
    let d = oracle(t)?.check(r.reduced()).map_err(|e| e.to_string())?;
    r.signature
        .find(r.reduced(), &d)
        .ok_or("output lost the signature")?;
    Ok(r)
}

fn median(mut v: Vec<usize>) -> usize {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

fn bench(t: &Toolchain, split: &str) -> Result<serde_json::Value, String> {
    let cases = corpus::split(split);
    let mut rows = Vec::new();
    let arms = [
        ("lines", Strategy::Lines),
        ("syntax", Strategy::Syntax),
        ("anchored", Strategy::Anchored),
    ];
    let mut sizes = [Vec::new(), Vec::new(), Vec::new()];
    let mut checks = [0usize; 3];
    for (name, src) in &cases {
        let mut row = serde_json::json!({"case": name, "original_bytes": src.len()});
        for (i, (arm, s)) in arms.iter().enumerate() {
            let r = run(t, src, *s)?;
            sizes[i].push(r.reduced().len());
            checks[i] += r.checks;
            row[*arm] = serde_json::json!({"bytes": r.reduced().len(), "checks": r.checks, "exhausted": r.exhausted});
        }
        rows.push(row);
    }
    let med: Vec<usize> = sizes.into_iter().map(median).collect();
    let smaller = 100.0 * (1.0 - med[2] as f64 / med[0] as f64);
    let fewer = 100.0 * (1.0 - checks[2] as f64 / checks[1] as f64);
    Ok(serde_json::json!({
        "split": split, "toolchain": t.version, "cases": cases.len(),
        "median_bytes": {"lines": med[0], "syntax": med[1], "anchored": med[2]},
        "total_checks": {"lines": checks[0], "syntax": checks[1], "anchored": checks[2]},
        "primary": {"anchored_smaller_than_lines_pct": smaller, "threshold_pct": 25.0, "met": smaller >= 25.0},
        "ablation": {"anchored_fewer_checks_than_syntax_pct": fewer, "threshold_pct": 10.0, "met": fewer >= 10.0},
        "rows": rows,
    }))
}

/// Second preregistered experiment: nomination gate against `Anchored`.
fn gate(t: &Toolchain) -> Result<serde_json::Value, String> {
    let cases = corpus::connected();
    let (mut rows, mut checks, mut sizes) = (
        Vec::new(),
        [Vec::new(), Vec::new()],
        [Vec::new(), Vec::new()],
    );
    for (name, src) in &cases {
        let mut row = serde_json::json!({"case": name, "original_bytes": src.len()});
        for (i, (arm, s)) in [("anchored", Strategy::Anchored), ("gated", Strategy::Gated)]
            .iter()
            .enumerate()
        {
            let r = run(t, src, *s)?;
            checks[i].push(r.checks);
            sizes[i].push(r.reduced().len());
            row[*arm] = serde_json::json!({"bytes": r.reduced().len(), "checks": r.checks, "exhausted": r.exhausted});
        }
        rows.push(row);
    }
    let [ca, cg] = checks.map(median);
    let [sa, sg] = sizes.map(median);
    let fewer = 100.0 * (1.0 - cg as f64 / ca as f64);
    Ok(serde_json::json!({
        "experiment": "nomination-gate", "toolchain": t.version, "cases": cases.len(),
        "median_checks": {"anchored": ca, "gated": cg}, "median_bytes": {"anchored": sa, "gated": sg},
        "fewer_checks_pct": fewer, "threshold_pct": 20.0, "met": fewer >= 20.0 && sg <= sa, "rows": rows,
    }))
}

fn main() -> Result<(), String> {
    let t = Toolchain::discover().map_err(|e| e.to_string())?;
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let out = args
        .next()
        .ok_or("usage: wh-bench <dev|held-out> <file> | samples <dir>")?;
    let write = |path: &str, v: &str| std::fs::write(path, v).map_err(|e| e.to_string());
    if command == "samples" {
        for (name, src) in corpus::demos() {
            let r = run(&t, src, Strategy::Gated)?;
            let b = wh_bundle::Bundle::new(&t.version, "2021", r);
            write(
                &format!("{out}/{name}.json"),
                &serde_json::to_string(&b).map_err(|e| e.to_string())?,
            )?;
            println!(
                "{name}: {} -> {} bytes, {} checks\n{}",
                b.reduction.original().len(),
                b.reduction.reduced().len(),
                b.reduction.checks,
                b.reduction.reduced()
            );
        }
        return Ok(());
    }
    let report = if command == "gate" {
        gate(&t)?
    } else {
        bench(&t, &command)?
    };
    write(&out, &format!("{report:#}\n"))?;
    let mut shown = report.clone();
    shown.as_object_mut().map(|o| o.remove("rows"));
    println!("{shown:#}");
    Ok(())
}
