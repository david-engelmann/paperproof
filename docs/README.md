# Documentation

This directory holds the reference and the records behind paperproof.
The command line usage and a runnable example stand in the
[repository README](../README.md). [BRIEF.md](BRIEF.md) is a short
talking point that states the problem, why a second check matters
now, how the tool works, and the results of running every committed
example.

## Reference

- [INVARIANTS.md](INVARIANTS.md) lists each invariant the verifier holds, traced to the code and tests that hold it.
- [ATTESTATION-EXPORT.md](ATTESTATION-EXPORT.md) describes the verdict export as an in-toto Statement and as a DSSE envelope.
- [PERFORMANCE.md](PERFORMANCE.md) reports release-mode throughput benchmarks for `paperproof-core`.
- The decision record stands in [DECISIONS.md](../DECISIONS.md) at the repository root.

## Crate documentation

The public types and functions of the core crate, and the command line
helpers, are documented in rustdoc comments. From the repository root,
`cargo doc --workspace --no-deps --open` builds that documentation and
opens it.

## Examples, Handbook, and Media

- [examples/README.md](../examples/README.md) indexes the runnable examples, each with its captured output.
- [book/](../book/) holds the 12-chapter operator handbook built with `mdBook` and published alongside the client-side WASM Verdict Studio and rustdoc API reference.
- [media/demo.gif](media/demo.gif) and the SVGs/PNGs under `docs/media/` and `docs/assets/` are generated deterministically by `tools/render_assets` from real runs of the built binary.

## Extraction design and measurement

Extraction finds claims in reports that carry no evidence markers. Each
pattern set was measured on a frozen corpus before it was trusted.

- [M1-EXTRACTION-MEASUREMENT.md](M1-EXTRACTION-MEASUREMENT.md) sets the measurement protocol.
- [M1-RESULTS.md](M1-RESULTS.md) reports pattern set v0, with its artifacts under [m1/](m1/).
- [M2-PLAN.md](M2-PLAN.md) plans the git claim classes and the v1 re-measurement.
- [M2-EXTRACTION-V1-RESULTS.md](M2-EXTRACTION-V1-RESULTS.md) reports pattern set v1, with its artifacts under [m2/](m2/).
- [M3-EXTRACTION-V2-RESULTS.md](M3-EXTRACTION-V2-RESULTS.md) reports pattern set v2, with its artifacts under [m3/](m3/).
- [M4-DESIGN.md](M4-DESIGN.md) records the design of the extract mode, with its demo under [m4/](m4/).
- [EXTRACTION-V3-DESIGN.md](EXTRACTION-V3-DESIGN.md) and [EXTRACTION-V3-RESULTS.md](EXTRACTION-V3-RESULTS.md) cover pattern set v3, with its artifacts under [v3/](v3/).

## Field runs

The [field-runs/](field-runs/) archive holds 74 dated `FIELD-RUN` notes,
each recording one run of the verifier over a set of real claims, with
the claims extracted and the verdict reached. [FIELD-CENSUS-2026-11-28.md](FIELD-CENSUS-2026-11-28.md)
is a census across those runs.
