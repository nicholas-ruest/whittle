# Context map

`Intake → Syntax → Transformation → Search → Session → Evidence → Publication → Persistence`
`Verification (rustc) → Diagnostics → Identity → Search`

Full DDD qualification requires an aggregate, invariant, domain event and test. Only contexts with a real event are counted; the rest are modules with boundaries, not claimed as more.

## Intake
Crates: wh-source, wh-screen. Aggregate: admitted source. Invariant: bounded size; no file or code loading. Domain event: none. Port: none. Anti-corruption layer: none. Core tests: wh-screen.

## Syntax
Crates: wh-lex, wh-tree. Aggregate: unit list. Invariant: units never split a token. Domain event: none. Port: none. Anti-corruption layer: rustc_lexer wrapper. Core tests: wh-tree.

## Diagnostics
Crates: wh-diag. Aggregate: diagnostic. Invariant: noise lines ignored. Domain event: none. Port: none. Anti-corruption layer: rustc JSON decoder. Core tests: wh-diag.

## Identity
Crates: wh-signature. Aggregate: Signature. Invariant: same error, no added errors. Domain event: none. Port: none. Anti-corruption layer: none. Core tests: wh-signature.

## Transformation
Crates: wh-edit, wh-passes, wh-deps. Aggregate: edit set. Invariant: no partial overlap. Domain event: none. Port: none. Anti-corruption layer: none. Core tests: wh-edit.

## Search
Crates: wh-ddmin, wh-strategy. Aggregate: search run. Invariant: each accepted program is shorter. Domain event: none. Port: Judge. Anti-corruption layer: none. Core tests: wh-strategy.

## Verification
Crates: wh-oracle, wh-cache, wh-rustc. Aggregate: budgeted oracle. Invariant: hard check cap. Domain event: none. Port: Oracle. Anti-corruption layer: rustc process adapter. Core tests: wh-oracle.

## Evidence
Crates: wh-journal. Aggregate: Journal. Invariant: chain intact, sizes decrease. Domain event: Step (a recorded accepted reduction). Port: none. Anti-corruption layer: none. Core tests: wh-journal.

## Session
Crates: wh-engine, wh-api. Aggregate: Reduction. Invariant: failed requests keep accepted state. Domain event: none. Port: Oracle. Anti-corruption layer: none. Core tests: wh-api.

## Publication
Crates: wh-bundle, wh-wasm. Aggregate: Bundle. Invariant: seal and trace verify. Domain event: none. Port: none. Anti-corruption layer: none. Core tests: wh-bundle.

## Persistence
Crates: wh-store. Aggregate: saved envelope. Invariant: atomic replace, versioned. Domain event: none. Port: none. Anti-corruption layer: none. Core tests: wh-store.
