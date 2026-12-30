# 🪵 Whittle

**You have a Rust file that fails to compile and you want to report it. Whittle cuts it down while keeping the same error, and shows you every cut.**

It is for maintainers and contributors who need a minimal reproducer. On 2026-12-29 rust-lang/rust had 177 open issues labelled [`E-needs-mcve`](https://github.com/rust-lang/rust/labels/E-needs-mcve).

> **Release status: not qualified.** `scripts/validate.sh` fails its qualification stage (see [What is not met](#what-is-not-met)), so CI is red by design and no public demo is deployed.

![Desktop: before and after columns with the preserved borrow error highlighted](docs/assets/desktop.png)

<img src="docs/assets/mobile.png" width="320" alt="Phone width: wrapped unified diff under a sticky error signature">

## Enterprise integrations (2 of the 3 required)

| Project · organisation | License | Version / revision | Runtime role · code | Test (success and rejection) | Lost without it |
|---|---|---|---|---|---|
| [rustc_lexer](https://github.com/rust-lang/rust) · rust-lang | MIT OR Apache-2.0 | `ra-ap-rustc_lexer` 0.185.0, checksum in `Cargo.lock` (the crate carries no git revision) | Tokenises every program for splitting and screening · `crates/wh-lex` | `lifetimes_chars_and_raw_identifiers_differ`, `unterminated_input_is_an_error` | Token boundaries that match the compiler |
| [cap-std](https://github.com/bytecodealliance/cap-std) · Bytecode Alliance | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 4.0.3 · `b7acf8e8807fe3fab991884d2208b7e03d35a409` | Confines local server file reads · `crates/wh-server` | `symlink_out_of_the_web_root_is_not_followed` | Protection against symlinks leaving the web root |

The installed `rustc` is the oracle that judges every candidate. It is also a rust-lang project, so it does not add a third organisation.

## Ruvnet integrations (0 of the 3 required)

None. No eligible project (outside the cooldown) does real work in a source reducer, and a token dependency would not count.

## What it does

![Oracle loop](docs/assets/oracle-loop.svg)

1. Compiles your file twice and records the first error: code, message and the highlighted text.
2. Tries removing code in groups, compiling each candidate.
3. Keeps a candidate only if the same error is there **and no new error appeared**.
4. Gives you the reduced file, issue text, a repro script and a replayable bundle.

![Nomination gate](docs/assets/nomination-gate.svg)
![Delta debugging](docs/assets/delta-debugging.svg)
![Sealed trace](docs/assets/trace-seal.svg)

## Run it

Needs Rust 1.99.1 with `wasm32-unknown-unknown`, Node 22 and wasm-pack 0.15.1.

```sh
(cd web && npm ci && npm run wasm && npm run build)
cargo run --release -p wh-server      # http://127.0.0.1:4173
scripts/validate.sh                   # every gate; fails today
scripts/validate.sh engineering       # build and test stages only
cargo run --release -p wh-bench -- held-out evidence/bench-held-out.json
cargo run --release -p wh-bench -- gate evidence/bench-gate.json
```

## Measured results

Thresholds were written in [`docs/PREREGISTRATION.md`](docs/PREREGISTRATION.md) before each held-out set ran.

| Experiment (24 held-out synthetic programs each) | Median output | Compilations | Threshold |
|---|---|---|---|
| Line-based delta debugging (baseline) | 434 B | 9904 total | |
| Syntax-aware, unordered | 107 B | 578 total | |
| Syntax-aware, ordered by distance from the error | 107 B | 457 total | ≥25% smaller than baseline: **met**; ≥10% fewer than unordered: **met** |
| Ordered, second set | 99 B | 54 median | |
| Ordered with the nomination gate, second set | 99 B | 11 median | ≥20% fewer: **met** |

The gate adapts one idea from [arXiv 2612.45127](https://arxiv.org/abs/2612.45127) (28 December 2026, about microservice logs): nominate suspects, keep their neighbours, drop the rest before the expensive search. It is not a replication and no novelty is claimed. In the second set the faulty item **never** refers to the filler, so one bulk delete is correct by construction. That strongly favours the gate, and the result should not be read as an expected gain on real bug reports. Per-case figures are in `evidence/bench-gate.json`; one case gained far less (E0369-20: 50 to 34 compilations). The first set is six templates at four sizes, not 24 independent programs. The preregistration for experiment 2 was publicly committed (`280db7b`, 21:22) before its results were written (21:29). Experiments were re-run on the final source after review fixes, without changing method or thresholds.

## Architecture

```mermaid
graph LR
  UI[web: TypeScript] --> W[wh-wasm] --> B[wh-bundle]
  UI --> S[wh-server] --> A[wh-api]
  A --> SC[wh-screen] --> L[wh-lex]
  A --> R[wh-rustc] --> D[wh-diag] --> SRC[wh-source]
  A --> ST[wh-store]
  A --> E[wh-engine] --> ST2[wh-strategy]
  E --> C[wh-cache] --> O[wh-oracle]
  E --> J[wh-journal]
  E --> SG[wh-signature]
  ST2 --> P[wh-passes] --> ED[wh-edit]
  ST2 --> DD[wh-ddmin]
  ST2 --> DP[wh-deps] --> T[wh-tree] --> L
  B --> E
```

21 production crates plus the `wh-bench` harness. Independent review judged `wh-passes`, `wh-cache` and `wh-edit` to be thin splits, so 18 count as substantive. [27 decisions](docs/adr/README.md) and the [context map](docs/CONTEXTS.md).

## Language inventory

Run `python3 scripts/gates.py` for the current line counts. Handwritten TypeScript is presentation and transport only; diffing, validation and screening are Rust. The only handwritten JavaScript is the screenshot tool and lint configuration.

## Privacy and security

Nothing is uploaded. The server listens on 127.0.0.1, checks the Host header and content type, runs `rustc` with an empty environment in a private directory, and refuses programs that include files, use inline assembly, path or link attributes, procedural macros, external crates or file modules. **This is screening, not a sandbox.** Only reduce code you would compile.

## Limits

- One library file using the standard library. No Cargo projects, dependencies, ICE crashes or linker errors.
- Output is locally minimal for these edit types, not the smallest possible program.
- The bundle seal detects edits. It is not a signature.
- No comparison was run against C-Reduce, Perses, [treereduce](https://github.com/langston-barrett/treereduce) or [cargo-minimize](https://github.com/Noratrieb/cargo-minimize), which are established prior art and handle more than Whittle does.
- The demo programs are invented.

## What is not met

`python3 scripts/gates.py` is the authoritative list. On the final source it reports 8 passed and 5 failed: 18 of 20 substantive crates, 1 of 10 bounded contexts with a real domain event, 2 of 3 enterprise organisations, 0 of 3 Ruvnet projects, and no replicated same-week method with novelty evidence.

The Ruvnet gap was checked against the build ledger: `midstreamer-temporal-compare`, `sublinear` and RuVector are inside the 10-success cooldown. `rvm-witness` is eligible, but its chain uses a 64-bit FNV hash, weaker than the SHA-256 trace already here, so adding it would be token use.

Because of these gates no hosted demo is published. Browser traces of the local production build are in [`evidence/browser-traces/`](evidence/browser-traces/).

MIT © 2026 Nicholas Ruest
