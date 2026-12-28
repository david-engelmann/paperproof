# 60-Second Quickstart

Install `paperproof` using the checksum-verified installer, Homebrew, `cargo-binstall`, or Cargo:

```sh
curl -fsSL https://raw.githubusercontent.com/david-engelmann/paperproof/v0.3.0/install.sh | sh
```

Or install via Homebrew:

```sh
brew install david-engelmann/tap/paperproof
```

Or build from source:

```sh
cargo install paperproof
```

## 1. Verify a Clean Marked Report

The repository includes synthetic starter bundles under `examples/`. Run `verify` on `examples/quickstart`:

```sh
paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle
```

Expected output (`exit 0`):

```text
line 5: OK exists
line 6: OK span found verbatim
line 7: OK count 3
line 8: OK sha256 matches
claims checked: 4, not verified: 0, exit 0
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

## 2. Catch a Contradicted Count

Now run the same bundle against `examples/quickstart/report-wrong.md`, where line 7 claims `4` items instead of `3`:

```sh
paperproof verify examples/quickstart/report-wrong.md --bundle examples/quickstart/bundle
```

`paperproof` recomputes the count on disk and fails closed with `exit 1`:

```text
line 5: OK exists
line 6: OK span found verbatim
line 7: CONTRADICTED report says 4, recomputed 3
line 8: OK sha256 matches
claims checked: 4, not verified: 1, exit 1
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

## 3. Audit Unmarked Agent Prose

Run `extract` against plain prose in `examples/unmarked/report.md` using the evidence bundle in `examples/records/bundle`:

```sh
paperproof extract examples/unmarked/report.md --bundle examples/records/bundle
```

Trusted claim classes (`pr`, `tally`, `commit`) resolve against `records/pr-41.json` and `logs/gate.log`, while the missing commit repo and missing `PR 43` record fail closed with `exit 3`.
