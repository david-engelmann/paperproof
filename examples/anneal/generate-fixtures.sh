#!/usr/bin/env bash
# Reproducible generator for real cargo-anneal (anneal-v0.2.0-alpha.17) Receipt
# Schema v3 fixtures. Must run on x86_64-unknown-linux-gnu (glibc).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
SCALAR_SRC="$ROOT_DIR/examples/anneal/scalar"
OUT_DIR="$ROOT_DIR/examples/anneal/bundle/records"
BUNDLE_SRC="$ROOT_DIR/examples/anneal/bundle"
mkdir -p "$OUT_DIR"

if ! command -v cargo-anneal >/dev/null 2>&1; then
  cargo install cargo-anneal --version 0.2.0-alpha.17 --locked
fi

cargo anneal setup

WORK="$(mktemp -d "${TMPDIR:-/tmp}/anneal-gen.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

cp "$SCALAR_SRC/lib.rs" "$SCALAR_SRC/Spec.lean" "$SCALAR_SRC/Proof.lean" "$SCALAR_SRC/request.json" "$WORK/"
cp "$WORK/lib.rs" "$BUNDLE_SRC/lib.rs"

# 1. Scoped unit pass (selected_unit_verified)
(cd "$WORK" && cargo anneal verify --request request.json --receipt-out "$OUT_DIR/anneal-scoped.json")

# 2. Crate-scoped pass (crate_verified)
python3 - "$WORK/request.json" "$WORK/request-crate.json" <<'PY'
import json, sys
with open(sys.argv[1], "r", encoding="utf-8") as f:
    doc = json.load(f)
doc["scope"] = {"kind": "crate"}
with open(sys.argv[2], "w", encoding="utf-8") as f:
    json.dump(doc, f, indent=2)
PY
(cd "$WORK" && cargo anneal verify --request request-crate.json --receipt-out "$OUT_DIR/anneal-pass.json")

# 3. Scoped run with unsandboxed elaboration taint (tainted_selected_unit_verified, elaboration_sandbox = none)
(cd "$WORK" && cargo anneal verify --request request.json --allow-unsandboxed-elaboration --receipt-out "$OUT_DIR/anneal-tainted.json")

# 4. Crate-scoped with excluded trait item (excluded_items populated)
mkdir -p "$WORK/excl"
cp "$SCALAR_SRC/Spec.lean" "$SCALAR_SRC/Proof.lean" "$WORK/excl/"
cat >"$WORK/excl/lib.rs" <<'RS'
#[derive(Debug)]
pub struct Tag;

pub fn zero() -> u64 {
    0
}
RS
if (cd "$WORK/excl" && cargo anneal verify rustc lib.rs --crate-name scalar --edition 2021 --exclude-trait core::fmt::Debug --spec-file Spec=Spec.lean --proof-file Proof=Proof.lean --receipt-out "$OUT_DIR/anneal-excluded.json"); then
  echo "Generated real anneal-excluded.json"
else
  echo "Note: verify rustc --exclude-trait failed; check log" >&2
fi

# 5. Failing proof receipt (proof_failed)
cat >"$WORK/lib.rs" <<'RS'
pub fn zero() -> u64 {
    1
}
RS
set +e
(cd "$WORK" && cargo anneal verify --request request.json --receipt-out "$OUT_DIR/anneal-fail.json")
fail_rc=$?
set -e
if [ "$fail_rc" -eq 0 ]; then
  echo "expected mutated scalar lib.rs to fail verification" >&2
  exit 1
fi

ls -la "$OUT_DIR"
