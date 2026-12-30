#!/usr/bin/env python3
"""Qualification gates from the run contract. Exits 1 while any is unmet.
A gate that needs human judgement stays unmet until evidence says otherwise."""
import json, re, sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
read = lambda p: json.loads((root / p).read_text())
results = []
gate = lambda name, ok, detail: results.append((name, bool(ok), detail))

crates = []
for d in sorted((root / "crates").iterdir()):
    src = "".join(f.read_text() for f in d.glob("src/**/*.rs"))
    if d.name != "wh-bench" and "#[test]" in src:
        crates.append(d.name)
thin = [c for c in read("docs/crate-review.json")["thin_splits"] if c in crates]
gate("substantive production crates >= 20", len(crates) - len(thin) >= 20, f"{len(crates) - len(thin)} ({len(thin)} of {len(crates)} judged thin by independent review)")

adrs = [p for p in (root / "docs/adr").glob("[0-9]*.md")
        if all(h in p.read_text() for h in ("## Context", "## Alternatives", "## Decision", "## Consequences", "## Validation"))]
gate("ADRs >= 25", len(adrs) >= 25, str(len(adrs)))

ctx = read("docs/contexts.json")
full = [c["name"] for c in ctx if c["aggregate"] and c["invariant"] and c["domain_event"] and c["tested_in"]]
gate("fully qualifying bounded contexts >= 10", len(full) >= 10, f"{len(full)} of {len(ctx)} documented")

integ = read("docs/integrations.json")
lock = (root / "Cargo.lock").read_text()
tests = "".join(f.read_text() for f in root.glob("crates/*/src/**/*.rs"))
for kind in ("enterprise", "ruvnet"):
    good = [i for i in integ[kind]
            if f'name = "{i["crate"]}"\nversion = "{i["version"]}"' in lock and f'fn {i["test"]}(' in tests]
    orgs = {i["organization"] for i in good}
    projects = {i["project"] for i in good}
    n = len(orgs) if kind == "enterprise" else len(projects)
    gate(f"{kind} integrations >= 3", n >= 3, str(n))

import hashlib
digest = hashlib.sha256()
for f in sorted(root.glob("crates/*/src/**/*.rs")):
    digest.update(f.relative_to(root).as_posix().encode() + f.read_bytes())
if "--source-digest" in sys.argv:
    print(digest.hexdigest()); sys.exit(0)
stamp = root / "evidence/source.sha256"
gate("benchmark evidence matches current source", stamp.exists() and stamp.read_text().strip() == digest.hexdigest(), "evidence/source.sha256")

held = read("evidence/bench-held-out.json")
gate("held-out reduction threshold", held["primary"]["met"], f'{held["primary"]["anchored_smaller_than_lines_pct"]:.1f}% smaller than line baseline')
gate("same-week mechanism threshold", read("evidence/bench-gate.json")["met"], f'{read("evidence/bench-gate.json")["fewer_checks_pct"]:.1f}% fewer compilations')
fr = read("docs/frontier.json")
gate("frontier: replicated method with novelty evidence", fr["replication"] and fr["novelty_claim"], "adaptation only; no novelty claim")

svgs = [p for p in (root / "docs/assets").glob("*.svg") if "<animate" in p.read_text()]
gate("animated SVG explainers >= 4", len(svgs) >= 4, str(len(svgs)))
gate("desktop and mobile screenshots", all((root / f"docs/assets/{n}.png").exists() for n in ("desktop", "mobile")), "docs/assets")
gate("MIT licence", (root / "LICENSE").read_text().startswith("MIT License"), "LICENSE")

lines = lambda pats: sum(len(f.read_text().splitlines()) for p in pats for f in root.glob(p))
rs, ts = lines(["crates/*/src/**/*.rs"]), lines(["web/src/*.ts"])
gate("Rust >= 80% of functional source", rs / (rs + ts) >= 0.8, f"Rust {rs}, TypeScript {ts} (includes inline Rust tests)")

for name, ok, detail in results:
    print(f'{"PASS" if ok else "FAIL"}  {name}: {detail}')
failed = sum(not ok for _, ok, _ in results)
print(f"{len(results) - failed} passed, {failed} failed")
sys.exit(1 if failed else 0)
