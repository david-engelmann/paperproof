# Introduction & Design Model

`paperproof` is a deterministic, offline verifier for work reports produced by software agents or humans.

When an agent reports that a changelog contains three items, a digest matches, a test suite passed with zero failures, a pull request merged, or a commit changed four files, a human reviewer normally re-opens files, greps logs, or trusts the summary. `paperproof` checks those mechanical assertions against an isolated evidence bundle before anyone signs off.

## Core Thesis

Verification belongs outside the agent runtime:

1. **No report execution (`INV-1`)**: Nothing named inside a report is ever run. `paperproof-core` never spawns processes. The CLI runs only fixed, read-only `git -C <bundle>/repo` subcommands against hex-validated commit identifiers.
2. **No network calls (`INV-2`)**: Verification, prose extraction, bundle inspection, and MCP tool execution are strictly offline. Host states are read from flat JSON files carried inside `records/`.
3. **Fail closed (`INV-3`)**: Missing files, missing repositories, missing host records, escaping paths, and malformed claim lines never count as passes.
4. **Deterministic (`INV-4`)**: No wall-clock timestamps and no unordered map iteration appear in verdicts, JSON, SARIF, in-toto Statements, or DSSE envelopes.
5. **Contained (`INV-5`)**: Absolute paths, drive prefixes, NUL bytes, `..` traversal, and symlinks inside the bundle are rejected.
6. **Bounded semantic claim (`INV-7`)**: Every human verdict and attestation preserves the semantic limit notice verbatim: `paperproof` proves that cited spans exist, hashes match, counts recompute, and cited commits resolve; it never claims a span logically proves the prose attached to it.

## Two Verification Paths

- **Marked Reports (`verify`)**: Lines starting with `- CLAIM:` ending in one `[evidence: ...]` marker. All 12 marker specs are active and fail closed.
- **Unmarked Prose (`extract`)**: Real-world agent reports rarely carry explicit markers. `extract` scans plain prose for claim classes proven at or below a 2% false-positive rate across four frozen evaluation corpora (`3,389` hand-adjudicated claims) plus `72` live fleet field runs.
