# Changelog

All notable changes to `paperproof` are documented in this file.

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
