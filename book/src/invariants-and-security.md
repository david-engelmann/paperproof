# Hard Invariants & Security

Every change to `paperproof` is gated on eight documented invariants (`docs/INVARIANTS.md` & `AGENTS.md`).

## Non-Negotiable Contract

1. **Zero external runtime dependencies**: `paperproof-core` and `paperproof-cli` depend solely on the Rust standard library (`std`). Supply-chain auditing via `cargo-deny` enforces zero transitive runtime crates.
2. **INV-1 (Zero report execution)**: Nothing cited in a report is executed. `paperproof-core` contains zero `Command` calls (`unsafe_code = "forbid"`). CLI git checks permit only fixed read-only subcommands on hex-validated SHAs.
3. **INV-2 (Zero network)**: Zero socket or HTTP operations exist in verification, extraction, inspection, or MCP handlers.
4. **INV-3 (Fail closed)**: Missing files, records, or repos return `UNVERIFIABLE` (`exit 3`), never `OK`. Exit code precedence is strictly `1 > 3 > 2`.
5. **INV-4 (Determinism)**: No `SystemTime::now()` or randomized `HashMap` ordering leaks into verdicts, JSON, SARIF, in-toto Statements, or DSSE output.
6. **INV-5 (Bundle containment)**: `validate_rel_path` + canonical/lstat checks reject `..`, leading `/` or `\`, drive prefixes, NUL bytes, and symlinks.
7. **INV-7 (Semantic boundary)**: Neither CLI text, JSON, nor attestations ever strip the semantic limit notice.
8. **D22 immutability & historical preservation**: `PREDICATE_TYPE` stays fixed at `https://github.com/david-engelmann/crosscheck/attestation/verdict/v1`, and frozen historical notes (`DECISIONS.md`, `docs/field-runs/*`, `docs/FIELD-CENSUS-2026-11-28.md`, `docs/m1..v3/*`) remain immutable.

## Reporting Vulnerabilities

See `SECURITY.md` at the repository root for coordinated disclosure instructions.
