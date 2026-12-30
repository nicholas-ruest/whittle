# Whittle: final receipt (slot 4, 2026-12-29 Toronto)

**Outcome: INCOMPLETE. Not qualified, not deployed, not added to the success ledger or Core Memory.**

**Why it was relevant:** rust-lang/rust had 177 open `E-needs-mcve` issues today.
**Who uses it:** Rust maintainers and contributors preparing a compiler-error report.
**Problem solved:** cutting a failing single-file program down by hand while keeping the same error.
No real issue was tried; some of those 177 are compiler crashes, which are out of scope.

## Verified (independent pass, after the authoring session ended)
- Public repository: https://github.com/nicholas-ruest/whittle-dream-machine-20261229 (default branch `main`, anonymous HTTP 200).
- Source SHA checked by hosted CI: `45b2ad6a883346101539f2fe4ae6e7ac5777fc85`, run 52670085094
  - engineering: **success**
  - qualification: **failure** (`python3 scripts/gates.py`)
  - deploy: **skipped**
- This receipt is committed after that SHA and changes no code.
- Local `scripts/validate.sh` (full command): **exit 1** at qualification. Every engineering stage before it passed: 72 Rust tests, 5 web tests, 14 browser tests (desktop and phone), Clippy with warnings denied, RustSec, production npm audit.
- Public demo: none. The Pages address returns 404, so there is **no deployed browser journey and no deployed SHA**.
- Source digest bound to the benchmarks: `96059b667714df07d0aa44af2c85c60c2499f4d5297aa9b0927a239bbecd6525`

## Defects found and fixed in the independent pass
- Activating a history step dropped keyboard focus to the page body.
- Escape did not close "Reduce your own".
- Focus was lost after a reduction and after undo.
- The footer said the page does not run rustc even when the local server had just done so.
- "Undo import" also appeared after a reduction; it now reads "Undo".

Browser tests cover the history focus, Escape and undo focus. Long identifiers and long string literals were checked once on the local server at 1440 and 360 px: they wrap, with no page overflow. That probe is not a committed test.

Screenshots in `docs/assets/` were regenerated and the desktop and 360 px images inspected. At phone width the step strip clips the neighbouring step at its left edge; it scrolls, and was left as is. Traces of three journeys against the local production build are in `evidence/browser-traces/`, with home-directory paths rewritten.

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

## Why the gaps were not closed
- Ruvnet: `midstreamer-temporal-compare`, `sublinear` and RuVector are inside the 10-success cooldown. `rvm-witness` is eligible, but its 64-bit FNV chain is weaker than the SHA-256 trace already here. I did not add a token dependency.
- Third enterprise organisation: the one candidate considered, Microsoft's Monaco editor for pasting a file, was not added. My expectation is that it would require loosening the page's `style-src 'self'` policy; I did not test that. It would not have unlocked publication.
- Frontier: the preregistered experiments pass, but no replication or novelty can be claimed. I ran no new literature search; the author's searches are in `docs/frontier.json`.
- Crates and contexts: reaching 20 and 10 would need real new responsibilities, not renames or added event types with no consumer.

## Integrations
rust-lang `ra-ap-rustc_lexer` 0.185.0 (lockfile checksum; no git revision in the crate). Bytecode Alliance `cap-std` 4.0.3 at `b7acf8e8807fe3fab991884d2208b7e03d35a409`. Ruvnet: none.

## Language inventory (handwritten)
Rust 3156 lines including inline tests; TypeScript 365. JavaScript: screenshot tool and lint configuration only. Generated WASM glue is not committed.

## Limits
One standard-library file; no Cargo projects or compiler crashes. Token screening is not a sandbox. The bundle seal is not a signature. No comparison with C-Reduce, Perses, treereduce or cargo-minimize. Screenshots were inspected by agents, not by a person. The sync worker makes one commit per change, so intermediate commits may not build.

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
    66347c99df08d71fa87123e17fa9fcf0418859903f87732f6f54201926c8206a  evidence/browser-traces/journeys-a-tampered-import-06e8b-nd-a-good-one-can-be-undone.zip
    6cdde72603a996d2b55f967bf96769917f881e0cbc313a8bd35b9b4c9e854c65  evidence/browser-traces/journeys-reload-restores-the-file-and-step-desktop.zip
    2b984f666b9fac9ca0a63ee800b22d14b2aacd7f8c11fb8bbbf074f0b580c0f0  evidence/browser-traces/journeys-sample-opens-reduced-step-replay-and-copy-work-desk.zip
    7d06792a9c7fa1b06cb0d0a919b260f7e0e0d8331cff742d3bd140d433dc319a  Cargo.lock
    9f34f37abb9a950f07201ac98985f64a2b7def13b09477cdf60bb64965d831a4  web/package-lock.json
