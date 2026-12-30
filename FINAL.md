# Whittle: final receipt (slot 4, 2026-12-29 Toronto)

**Outcome: INCOMPLETE. Not qualified, not deployed, not added to the success ledger or Core Memory.**

**Why it was relevant:** rust-lang/rust had 177 open `E-needs-mcve` issues today.
**Who uses it:** Rust maintainers and contributors preparing a compiler-error report.
**Problem solved:** cutting a failing single-file program down by hand while keeping the same error.
No real issue was tried; some of those 177 are compiler crashes, which are out of scope.

## Verified
- Public repository: https://github.com/nicholas-ruest/whittle-dream-machine-20261229 (default branch `main`)
- Code SHA checked by hosted CI: `ad56b04bf1af28bca312aa83614df3a8e80e09df`, run 52667287350
  - engineering: **success** (evidence artifact `evidence-ad56b04bf1af28bca312aa83614df3a8e80e09df`)
  - qualification: **failure** (`python3 scripts/gates.py`)
  - deploy: **skipped**
- This receipt is committed after that SHA and changes no code.
- Local `scripts/validate.sh engineering`: exit 0. 72 Rust tests, 5 web tests, 12 browser tests (desktop and phone), Clippy with warnings denied, RustSec, production npm audit with 0 findings.
- Public URL: none. The Pages address returns 404.
- Source digest bound to the benchmarks: `96059b667714df07d0aa44af2c85c60c2499f4d5297aa9b0927a239bbecd6525`

## Gates: 8 pass, 5 fail
| Unmet | Actual |
|---|---|
| Substantive production crates (20) | 18 (21 exist; 3 judged thin by independent review) |
| Bounded contexts (10) | 1 of 11 documented has a real domain event |
| Enterprise organisations (3) | 2: rust-lang, Bytecode Alliance |
| Ruvnet projects (3) | 0 |
| Same-week frontier method with novelty evidence | adaptation only; no replication or novelty claim |

Also not done: the independent architect role and concept scoring against the 88/85 thresholds; 15 enterprise and 8 Ruvnet candidate evaluations; full DDD structure per context. `gates.py` does not check any of these.

## Measured (preregistered, synthetic programs)
- Held-out set 1: median 107 B vs 434 B for line-based delta debugging (75.3% smaller); 457 vs 578 compilations for ordering (20.9% fewer).
- Held-out set 2: nomination gate 11 vs 54 median compilations at the same 99 B (79.6% fewer). **The corpus strongly favours the gate**, because the faulty item never refers to the filler.

## Independent roles
Reviewer: 12 findings. Test writer: 28 tests, 5 failing on real defects. Those defects and reviewer findings 1-5 and 9-12 are fixed. Finding 6 is disclosed, not fixed. Findings 7 and 8 are partly addressed.

## Integrations
rust-lang `ra-ap-rustc_lexer` 0.185.0 (lockfile checksum; no git revision in the crate). Bytecode Alliance `cap-std` 4.0.3 at `b7acf8e8807fe3fab991884d2208b7e03d35a409`. Ruvnet: none.

## Language inventory (handwritten)
Rust 3156 lines including inline tests; TypeScript 358. JavaScript: screenshot tool and lint configuration only. Generated WASM glue is not committed.

## Limits
One standard-library file; no Cargo projects or compiler crashes. Token screening is not a sandbox. The bundle seal is not a signature. No comparison with C-Reduce, Perses, treereduce or cargo-minimize. Screenshots were inspected by the authoring agent, not by a person. The sync worker makes one commit per change, so intermediate commits may not build.

## Reproduce
    scripts/validate.sh engineering   # exit 0
    scripts/validate.sh               # exit 1 at qualification

## Hashes (SHA-256)
    69b64c5e762ef5390aa2d908c8569e380421eb86a301581da078b6b15a6f5f20  docs/assets/desktop.png
    61725b72940893934096b12644e00bcd39fc3227467bf4ec9b4cb2c53aff3fe0  docs/assets/mobile.png
    bf8cb03effcccf05cf23da72931e6e66f1b5a8786eb98ff0b918783575c02177  docs/assets/narrow.png
    d63a0d0c7af410a00612ee1e70e89c91de0f49039939ec35675808d03ca79460  web/public/samples/orchard-inventory.json
    75164bfec8ae5ea67d360253aee178d3f7cbb361ff9e2f9c6d5b17cd588b9529  web/public/samples/print-shop-queue.json
    91a7c4329b7c2ca13dc456c81863fffbde00e2c58b11dfeb95835d01ba9406f1  web/public/samples/tide-station.json
    966297b33ed0f9a17cb9568e780dec4b3d2ea76804c8503fd14e589881b9a9ee  evidence/bench-dev.json
    c1440c96fa64a0fd4e16ad72cd08dcdb847cc97d09e927a8b999f29ddd043f28  evidence/bench-gate.json
    ec3824eb912f1d83be2ee35c3778ea81614f29009fa06f864de25819c2c16c52  evidence/bench-held-out.json
    7d06792a9c7fa1b06cb0d0a919b260f7e0e0d8331cff742d3bd140d433dc319a  Cargo.lock
    9f34f37abb9a950f07201ac98985f64a2b7def13b09477cdf60bb64965d831a4  web/package-lock.json
