# Google Anneal Receipt Schema v3 Examples

Offline verification of `google/anneal` (`anneal-v0.2.0-alpha.17`) Receipt Schema v3 JSON snapshots carried under `bundle/records/`. `paperproof` never runs `cargo-anneal` at verification time (INV-1, INV-2).

## Fixture Generation

All five receipts were generated on `ubuntu-24.04` (`x86_64-unknown-linux-gnu` glibc) by CI workflow run `48480013022` running [`generate-fixtures.sh`](generate-fixtures.sh) with `cargo-anneal --version 0.2.0-alpha.17`:

| File | Scenario | Generation Command / Flag |
| --- | --- | --- |
| `bundle/records/anneal-pass.json` | Untainted `crate_verified` under `linux_bwrap` | `cargo anneal verify --request request-crate.json --receipt-out .../anneal-pass.json` |
| `bundle/records/anneal-scoped.json` | Scoped `selected_unit_verified` (`roots: ["zero"]`) | `cargo anneal verify --request request.json --receipt-out .../anneal-scoped.json` |
| `bundle/records/anneal-fail.json` | `proof_failed` on mutated `zero() -> 1` | `cargo anneal verify --request request.json --receipt-out .../anneal-fail.json` |
| `bundle/records/anneal-tainted.json` | `tainted_selected_unit_verified` (`none` sandbox) | `cargo anneal verify --request request.json --allow-unsandboxed-elaboration --receipt-out .../anneal-tainted.json` |
| `bundle/records/anneal-excluded.json` | `crate_verified` with `excluded_items` | `cargo anneal verify rustc lib.rs --crate-name scalar --edition 2021 --exclude-trait core::fmt::Debug --spec-file Spec=Spec.lean --proof-file Proof=Proof.lean --receipt-out .../anneal-excluded.json` |

## Running the Examples

Run from the repository root after `cargo build`:

```sh
# 1. All 8 claims pass when units, failure status, taint, and exclusions are stated accurately (exit 0)
./target/debug/paperproof verify examples/anneal/report.md --bundle examples/anneal/bundle

# 2. Overclaim caught: claims whole crate verified against selected_unit_verified without naming zero (exit 1)
./target/debug/paperproof verify examples/anneal/report-overclaim.md --bundle examples/anneal/bundle

# 3. Taint & exclusion rules fail closed: silent unsandboxed run and silent excluded_items (exit 3)
./target/debug/paperproof verify examples/anneal/report-tainted.md --bundle examples/anneal/bundle
```
