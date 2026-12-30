#!/usr/bin/env bash
# The one fixed validation command. Every stage must pass; nothing is skipped.
#   scripts/validate.sh            engineering then qualification
#   scripts/validate.sh engineering
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
if [ "${1:-all}" != "qualification" ]; then
  cargo fmt --all --check
  cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
  cargo test --locked --workspace --all-features
  cargo build --locked --workspace --release
  RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
  cargo package --workspace --allow-dirty --no-verify
  if grep -rnE '\bunsafe[[:space:]]*(\{|fn|impl|trait)' crates/*/src | grep -vE ':[0-9]+:[[:space:]]*//'; then echo "unsafe code found"; exit 1; fi
  cargo audit
  ( cd web
    npm ci --no-fund
    npm run wasm
    npm run typecheck
    npm run lint
    npm test
    npm run build
    npm audit --omit=dev
    npm run e2e )
  # Contract drift: recorded samples must still load through the current core.
  ( cd web && npx vitest run tests/core.test.ts )
fi
if [ "${1:-all}" != "engineering" ]; then
  python3 scripts/gates.py
fi
