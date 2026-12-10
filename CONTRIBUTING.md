# Contributing to paperproof

Thank you for contributing to `paperproof`. Read [README.md](README.md), [DECISIONS.md](DECISIONS.md), [docs/INVARIANTS.md](docs/INVARIANTS.md), and [AGENTS.md](AGENTS.md) before making changes so every pull request preserves the guarantees and conventions of the repository.

## Toolchain and prerequisites

Install Rust `1.91` or newer (matching `rust-toolchain.toml`) with `rustfmt`, `clippy`, and the `wasm32-unknown-unknown` target:

```sh
rustup target add wasm32-unknown-unknown
```

`paperproof-core` and `paperproof` have **zero external runtime dependencies** (Rust `std` only). Do not add third-party crates to the workspace crates without an explicit decision record update.

## Running the local gate

Every pull request must pass the full local gate with zero warnings:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings -D missing_docs" cargo doc --workspace --no-deps
cargo test --workspace --locked
cargo test --workspace --doc --locked
cargo check --locked -p paperproof-core --target wasm32-unknown-unknown
cargo test --locked --manifest-path playground/Cargo.toml
cargo run --locked --manifest-path tools/render_assets/Cargo.toml -- --check
cargo deny check advisories bans licenses sources
```

## Copy, typography, and historical integrity

- **Zero em or en dashes** (`U+2014`, `U+2013`) in code comments, documentation, SVG labels, and YAML.
- **Preserve historical records**: `DECISIONS.md`, `docs/field-runs/FIELD-RUN-*.md`, `docs/FIELD-CENSUS-2026-11-28.md`, and `docs/m1..v3/` archives are immutable historical records and must never be rewritten.
- **Synthetic fixtures**: All committed examples and test fixtures must remain synthetic and sanitized.

## Reporting security vulnerabilities

Do not open public issues for suspected security vulnerabilities. Follow the private disclosure instructions in [SECURITY.md](SECURITY.md).
