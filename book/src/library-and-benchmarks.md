# Rust Library & Benchmarks

Embed deterministic verification in Rust servers, browsers, or WASM workers with:

```toml
[dependencies]
paperproof-core = "0.2.0"
```

## Key Types (`paperproof_core`)

- `verify_report` / `verify_report_repo` / `verify_report_source`: Verify marked Markdown reports against `FsBundle` or custom `BundleSource` implementations (such as `MemoryBundle`).
- `extract::verify_extracted` / `verify_extracted_source`: Audit unmarked prose with trust filtering.
- `RepoFacts` & `MemoryRepo`: Plug in virtual commit/diff facts without spawning processes.
- `attest::{build_statement, build_envelope, render_attestation}`: Produce deterministic in-toto v1 Statements and unsigned DSSE envelopes using immutable D22 `PREDICATE_TYPE`.

## Measured Release Throughput

Measured offline via `cargo run --release --locked --example bench -p paperproof-core` on Apple Silicon (full methodology in `docs/PERFORMANCE.md`):

| Workload | Time per op (ns) | Throughput (ops/sec) |
| --- | --- | --- |
| `verify_report_source` (4 file claims) | `4765` | `209867` |
| `verify_report_source` (8 mixed + git claims) | `19923` | `50193` |
| `attest::build_envelope` (8 claims) | `31232` | `32019` |
| `verify_extracted_source` (unmarked prose) | `54806` | `18246` |
| `sha256_hex` (4 KiB) | `70917` | `14101` |
