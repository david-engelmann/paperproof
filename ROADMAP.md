# Roadmap

## Shipped in v0.2.0

- **Deterministic Verification Engine (`paperproof-core`)**: Pure `std` core verifying all 12 evidence marker forms (`exists`, `size`, `sha256`, `quote`, `count`, `commit`, `ancestor`, `diff files`, `diff touches`, `run` tallies, `pr` state, `ci` state) with fail-closed D5 exit codes (`0`/`1`/`2`/`3`/`64`/`66`).
- **Empirically Measured Unmarked Extraction**: Pattern set v2/v3 calibrated over 4 disjoint frozen corpora (107 reports, 3,389 adjudicated claims) and validated across 72 fleet field runs (1,335+ claims, 0 contradicted), separating `trusted` (<= 2% FP bar) from `provisional` (never moves exit code alone).
- **WASM-Ready `BundleSource` Seam**: `FsBundle`, `MemoryBundle`, and `MemoryRepo` run the identical verification, extraction, and attestation logic inside `wasm32-unknown-unknown` with zero `std::fs` coupling.
- **CLI & CI Integration (`paperproof`)**: `--help`, `--version`, `--format text|json|markdown|sarif|github`, `inspect`, `doctor`, `completions`, `--attest` (in-toto v1 Statement), `--attest-dsse` (DSSE envelope), and composite GitHub Action (`action.yml`).
- **Agent Surfaces**: Read-only stdio MCP server (`paperproof mcp`, `paperproof mcp-config`) plus Claude Code, Codex, Cursor, Gemini, and Glama plugin bundles.
- **Interactive WASM Verdict Studio**: Zero-server client-side WebAssembly playground and 12-chapter `mdBook` Operator Handbook on GitHub Pages.

## Planned After v0.2.0

- **Signed Attestation Verification Helpers**: Optional downstream DSSE envelope verification helpers in documentation and CI recipes (keeping `paperproof` itself key-free per D19/D22).
- **Extended Corpus Benchmarks**: Cross-ecosystem prose extraction calibration on non-fleet open-source agent reports under the M1 frozen-corpus protocol (D20).
- **Bundle Assembly Helpers**: Ergonomic optional bundle builder subcommand that snapshots cited files, `records/*.json`, and `manifest.json` from local git/test outputs while preserving offline-only verification.
