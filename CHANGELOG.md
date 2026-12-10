# Changelog

All notable changes to `paperproof` are documented in this file.

## [0.3.0] - 2026-12-10

### Added
- **Offline `google/anneal` Receipt Schema v3 Verifier (`paperproof_core::anneal`)**: Added four evidence markers reading bundled `records/anneal-NAME.json` snapshots without spawning `anneal` or touching the network: `[evidence: anneal NAME verdict == crate_verified|selected_unit_verified|failed]`, `[evidence: anneal NAME assumptions == N]`, `[evidence: anneal NAME sandbox == linux_bwrap|linux_landlock_seccomp]`, and `[evidence: anneal NAME input PATH sha256 == HEX]`.
- **Fail-Closed Receipt Parser & Scope/Taint Rules**: Enforced strict RFC 8259 parsing (rejecting duplicate JSON keys at any depth, unknown `schema_version`, and missing required fields with exit `2`), overclaim rejection (exit `1` when claiming crate/module verification against `selected_unit_verified` without naming the selected units), and taint/exclusion gating (exit `3` when non-empty `taint_reasons`, `elaboration_sandbox: "none"`, or `excluded_items` are not stated on the claim line).
- **Real `cargo-anneal 0.2.0-alpha.17` Fixtures & Playground Preset**: Added `examples/anneal/` with reproducible `generate-fixtures.sh` and real x86-64 Linux receipts (`pass`, `scoped`, `fail`, `tainted`, `excluded`), CLI `inspect` `anneal_records` inventory, and WASM Verdict Studio preset `anneal-receipt`.

## [0.2.0] - 2026-12-09

### Added
- **`BundleSource`, `MemoryBundle`, and `MemoryRepo` (`paperproof-core`)**: Pure `std` bundle abstraction allowing identical verification, extraction, and attestation rendering in both native filesystem runs and `wasm32-unknown-unknown`.
- **In-Core Attestation Module (`paperproof_core::attest`)**: Deterministic in-toto v1 Statement (`--attest`) and DSSE envelope (`--attest-dsse`) rendering shared by the CLI and WASM Verdict Studio, keeping the D22 `predicateType` immutable.
- **CLI Ergonomics & CI Formats (`paperproof`)**: Added `-h`/`--help`, `-V`/`--version`, `--format text|json|markdown|sarif|github` (OASIS SARIF 2.1.0 and GitHub workflow annotations), `inspect`, `doctor`, and `completions <shell>`.
- **Read-Only Stdio MCP Server & AI Client Plugins**: Added `paperproof mcp` (`verify_report`, `extract_report`, `inspect_bundle`, `attest_verdict`, all `readOnlyHint: true`, `openWorldHint: false`), `paperproof mcp-config`, and plugin manifests for Claude Code, Codex, Cursor, Gemini, and Glama.
- **Zero-Server WASM Verdict Studio (`playground/`)**: Interactive client-side WebAssembly workbench with 6 presets, live report and bundle editing, and JSON/in-toto/DSSE inspection deployed to GitHub Pages.
- **Distribution, Packaging & Governance**: Added composite GitHub Action (`action.yml`), `install.sh`, `install.ps1`, Homebrew formula (`packaging/homebrew/paperproof.rb`), `cargo-binstall` metadata, 5-target release workflow with SLSA build provenance, deterministic asset renderer (`tools/render_assets`), 12-chapter `mdBook` handbook, `examples/bench.rs`, and `docs/PERFORMANCE.md`.

### Changed
- **3-Home Naming Parity**: Renamed workspace crates from `crosscheck-core` / `crosscheck-cli` to `paperproof-core` / `paperproof` (binary `paperproof`), updated current-state docs and examples, and archived the 74 dated `FIELD-RUN-*.md` notes under `docs/field-runs/`.
- **Stricter Compiler & Portability Gates**: Fixed all 15 pre-existing clippy lints, enabled `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`, and `clippy::all = "deny"`, and normalized bundle/diff paths across Windows and Unix.
- **Retired Stale Next.js Demo**: Replaced `web/` with the live Rust WASM Verdict Studio.

### Fixed
- Guarded Windows builds against Unix-only symlink test calls and backslash path separator mismatches in `diff touches` and bundle walks.
- Enforced symlink rejection on individual `FsBundle::read_file` component traversals as well as directory walks (INV-5).
