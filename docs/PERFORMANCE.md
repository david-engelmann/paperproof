# Performance

`paperproof-core` runs offline with zero external runtime dependencies and compiles cleanly to native targets and `wasm32-unknown-unknown`.

## Measured Release Benchmarks

Measured on Apple Silicon with `cargo run --release -p paperproof-core --example bench` (LTO thin, single codegen unit, in-memory `MemoryBundle` and `MemoryRepo`):

| Operation | Latency (`ns/op`) | Throughput (`ops/s`) |
| --- | ---: | ---: |
| `verify_report_source` (4 file claims) | 4,765 | 209,867 |
| `verify_report_source` (8 mixed + git claims) | 19,923 | 50,193 |
| `attest::build_envelope` (8 claims, in-toto + DSSE) | 31,232 | 32,019 |
| `verify_extracted_source` (unmarked prose + records + logs) | 54,806 | 18,246 |
| `sha256_hex` (4 KiB payload, pure `std` FIPS 180-4) | 70,917 | 14,101 |

## Reproduce Locally

```sh
cargo run --release -p paperproof-core --example bench
```
