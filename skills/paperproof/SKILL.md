---
name: paperproof
description: Verify agent work reports deterministically offline against an evidence bundle (marked claims or empirically calibrated unmarked prose), inspect bundle records, and emit deterministic in-toto v1 or DSSE attestations without executing report commands or touching the network.
---

# paperproof

`paperproof` reads claims from a finished agent work report and recomputes each one from an offline evidence bundle, failing closed on contradicted or unbundled claims.

## Requirements

Check that `paperproof` is installed on `PATH`:

```sh
paperproof --version
```

If missing, install from crates.io (`cargo install paperproof --locked`) or via `install.sh`.

## Verify a marked report

```sh
paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle
paperproof verify examples/mixed/report.md --bundle examples/mixed/bundle --format markdown
paperproof verify examples/mixed/report.md --bundle examples/mixed/bundle --format sarif
```

Exit codes follow D5: `0` verified, `1` contradicted, `2` malformed, `3` unverifiable.

## Audit an unmarked report

```sh
paperproof extract examples/unmarked/report.md --bundle examples/records/bundle
```

`trusted` claims (explicit PRs, full SHAs, short commits, SHA-256 hashes, run tallies) govern the exit code; `provisional` claims (counts, bare `#N`) are printed for inspection without failing a run alone.

## Verify google/anneal Lean 4 receipts

```sh
paperproof verify examples/anneal/report.md --bundle examples/anneal/bundle
```

`records/anneal-NAME.json` (`google/anneal` Receipt Schema v3) markers check `verdict` (`crate_verified`, `selected_unit_verified`, `failed`), `assumptions == N`, `sandbox` (`linux_bwrap`, `linux_landlock_seccomp`), and `input PATH sha256 == HEX` offline:

- Overclaims against `selected_unit_verified` that omit selected units fail with `exit 1`.
- Undisclosed `taint_reasons`, `elaboration_sandbox: "none"`, or `excluded_items` fail with `exit 3`.
- Duplicate JSON keys at any depth, unknown `schema_version`, or missing required fields fail with `exit 2`.

## Inspect, doctor, and attest

```sh
paperproof inspect --bundle examples/records/bundle --json
paperproof doctor --bundle examples/records/bundle
paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle --attest-dsse
```

## MCP tools

When running through `paperproof mcp`, four strictly read-only tools are exposed over stdio JSON-RPC 2.0:

- `verify_report` checks marked claims against a local bundle directory or inline `files` map.
- `extract_report` audits unmarked prose claims against a local bundle directory or inline `files` map.
- `inspect_bundle` lists bundle files, SHA-256 digests, host records, manifest status, and repo HEAD.
- `attest_verdict` renders an unsigned deterministic in-toto v1 Statement or DSSE envelope.
