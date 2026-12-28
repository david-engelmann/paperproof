# paperproof Operator Handbook (`v0.3.0`)

`paperproof` is a deterministic, offline verifier for agent work reports. Given a Markdown report and a contained evidence bundle directory (files, test logs, host JSON records, `google/anneal` Lean 4 Receipt Schema v3 snapshots, and an optional git repository), it checks every verifiable claim on disk and fails closed.

Try it directly in your browser with zero install in the **[WASM Verdict Studio](https://david-engelmann.github.io/paperproof/playground/)**.

## What You Will Find Here

- **[User Guide](introduction.md)**: Claim syntax, `google/anneal` Receipt Schema v3 verification, empirical prose extraction across 4 frozen corpora (107 reports, 3,389 hand-adjudicated claims) and the published 72-run census plus ongoing fleet field runs, bundle layout, containment rules, and git resolution.
- **[Integration & Operations](exit-codes-and-ci.md)**: Fail-closed exit codes (`0`, `1`, `2`, `3`), JSON/SARIF/GitHub outputs, in-toto Statement & DSSE export, MCP server setup, and the zero-server [WASM Verdict Studio](https://david-engelmann.github.io/paperproof/playground/).
- **[Engineering & Reference](library-and-benchmarks.md)**: Embedding `paperproof-core` (`std`-only, `no_unsafe`, `wasm32`-ready), measured release throughput, and the non-negotiable invariants INV-1 through INV-8.

## Quick Links

- Repository: [github.com/david-engelmann/paperproof](https://github.com/david-engelmann/paperproof)
- Live Interactive Verdict Studio: [david-engelmann.github.io/paperproof/playground/](https://david-engelmann.github.io/paperproof/playground/)
- Rust API Documentation: [david-engelmann.github.io/paperproof/api/paperproof_core/](https://david-engelmann.github.io/paperproof/api/paperproof_core/index.html)
