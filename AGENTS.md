# Agent Instructions for `paperproof`

## Identity and Scope

`paperproof` is a deterministic, offline verifier for agent work reports. Given a Markdown report and an evidence bundle directory (files, logs, flat host `records/*.json`, and optional `repo/`), it verifies claims against the bundle and fails closed.

## Hard Invariants (Never Violate)

1. **Zero external runtime dependencies**: `crates/paperproof-core` and `crates/paperproof-cli` must depend on the Rust standard library only.
2. **INV-1 (Zero report execution)**: Never spawn processes from `paperproof-core`. The CLI's only subprocess is `git -C <bundle>/repo` with fixed read-only subcommands and hex-validated commit IDs.
3. **INV-2 (Zero network)**: Never make network calls in verification, extraction, inspection, or MCP paths.
4. **INV-3 (Fail closed)**: Unverifiable or missing evidence must exit non-zero (D5: `0` ok, `1` contradicted, `2` malformed, `3` unverifiable; precedence `1 > 3 > 2`). Provisional extracted claims never move the exit code alone.
5. **INV-4 (Determinism)**: No clocks or unordered iteration in verdicts, JSON, SARIF, in-toto Statements, or DSSE envelopes.
6. **INV-5 (Bundle containment)**: Reject absolute paths, drive prefixes, NUL bytes, `..` escapes, and symlinks.
7. **INV-7 (Semantic boundary)**: Never strip the semantic limit line from text verdicts or attestations.
8. **D22 immutability**: Never rename `PREDICATE_TYPE` (`https://github.com/david-engelmann/crosscheck/attestation/verdict/v1`).
9. **Historical integrity**: Never rewrite `DECISIONS.md`, `docs/field-runs/*`, `docs/FIELD-CENSUS-2026-11-28.md`, or `docs/m1..v3/*`.

## Required Verification Before Any Commit

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings -D missing_docs" cargo doc --workspace --no-deps
cargo test --workspace --locked
cargo test --workspace --doc --locked
cargo check --locked -p paperproof-core --target wasm32-unknown-unknown
```
