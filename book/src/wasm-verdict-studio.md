# WASM Verdict Studio

Because `paperproof-core` has zero external runtime dependencies and zero OS process spawning (`INV-1`), the entire verification engine compiles straight to `wasm32-unknown-unknown`.

## Zero-Server Browser Execution

The live Verdict Studio runs 100% client-side at:

**[david-engelmann.github.io/paperproof/playground/](https://david-engelmann.github.io/paperproof/playground/)**

There is no backend server, no telemetry, and no network egress once the page loads. Report text and virtual bundle files are evaluated in memory via `MemoryBundle` and `MemoryRepo`.

## Built-In Interactive Presets

The studio includes seven inspectable scenarios matching `examples/`:

1. `clean-release`: Six valid marked file, PR, and CI checks (`exit 0`).
2. `count-quote-lie`: Catches a reported item count that disagrees with the file (`exit 1`).
3. `record-log-forgery`: Verifies `logs/gate.log` and `records/pr-41.json` (`exit 1`).
4. `missing-evidence`: Demonstrates fail-closed `UNVERIFIABLE` on absent receipts (`exit 3`).
5. `unmarked-prose`: Runs empirical `extract` over plain prose (`exit 3` on unbacked claims).
6. `git-diff-violation`: Exercises `MemoryRepo` commit/diff assertions (`exit 1`).
7. `anneal-receipt`: Verifies Receipt Schema v3 snapshots, catching scoped overclaims (`exit 1`) and undisclosed taint (`exit 3`).

Edit any report line, toggle `verify` vs `extract`, add or edit virtual bundle files in JSON, and inspect both text verdicts and live in-toto DSSE payloads directly in your browser.
