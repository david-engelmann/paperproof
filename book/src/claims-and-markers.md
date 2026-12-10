# Claims & Marker Grammar

Every verified claim line in a marked Markdown report follows one explicit structural rule:

1. The line begins with `- CLAIM:`.
2. The line ends with exactly one trailing bracketed marker: `[evidence: ...]`.

Anything else on a `- CLAIM:` line (zero markers, multiple trailing markers, unknown marker keywords, or escaping paths) fails closed as `Malformed` (`exit 2`). Non-claim Markdown lines outside `- CLAIM:` are ignored by `verify`.

## All 16 Supported Evidence Markers

### File & Content Claims

| Marker Syntax | What `paperproof` Checks |
| --- | --- |
| `[evidence: exists PATH]` | Regular file exists inside bundle containment |
| `[evidence: size PATH == N]` | Exact byte length equals `N` |
| `[evidence: sha256 PATH == HEX]` | Lowercase or uppercase SHA-256 hex digest matches byte-for-byte |
| `[evidence: quote "SPAN" in PATH]` | Exact substring `"SPAN"` appears verbatim inside `PATH` |
| `[evidence: count "PATTERN" in PATH == N]` | Literal occurrence count; leading `^` anchors match to line start |

There is no full regex engine inside `paperproof-core`. `count` intentionally supports exact substring or `^`-anchored line-prefix matching (`count "^- " in notes.txt == 3`) so matching runs in guaranteed linear time with zero ReDoS surface.

### Run Log & Host Record Claims

| Marker Syntax | What `paperproof` Checks |
| --- | --- |
| `[evidence: run FACT in PATH == N]` | Last recorded `passed`, `failed`, `skipped`, or `exit` tally in `PATH` equals `N` |
| `[evidence: pr N state == merged]` | `records/pr-N.json` exists and records merged state |
| `[evidence: pr N state == open]` | `records/pr-N.json` exists and records open state |
| `[evidence: ci SHA state == success]` | `records/ci-SHA.json` exists and records `success` conclusion |
| `[evidence: ci SHA state == failure]` | `records/ci-SHA.json` exists and records `failure` conclusion |

### Anneal Lean 4 Formal Verification Receipts (`records/anneal-NAME.json`)

| Marker Syntax | What `paperproof` Checks |
| --- | --- |
| `[evidence: anneal NAME verdict == crate_verified\|selected_unit_verified\|failed]` | Base verdict of Receipt Schema v3 snapshot matches |
| `[evidence: anneal NAME assumptions == N]` | `assumptions` array length matches `N` |
| `[evidence: anneal NAME sandbox == linux_bwrap\|linux_landlock_seccomp]` | `elaboration_sandbox` matches containment backend |
| `[evidence: anneal NAME input PATH sha256 == HEX]` | Normalized `sources[].relative_path` digest matches `HEX` |

`anneal` markers enforce three additional fail-closed rules:
- **Strict Receipt Schema v3 (`exit 2`)**: Rejects unknown `schema_version`, duplicate JSON keys at any depth, and missing required fields.
- **Overclaim rule (`exit 1`)**: Rejects a line claiming a crate or module is verified/proven against a `selected_unit_verified` receipt unless the line names the selected units.
- **Taint rule (`exit 3`)**: Rejects any undisclosed non-empty `taint_reasons`, `elaboration_sandbox: "none"`, or `excluded_items` entry unless the claim line states it.

### Bundled Git Claims

| Marker Syntax | What `paperproof` Checks |
| --- | --- |
| `[evidence: commit SHA]` | Hex commit SHA resolves inside bundled `repo/` |
| `[evidence: ancestor A of B]` | Commit `A` is an ancestor of commit `B` |
| `[evidence: diff A..B files == N]` | File count changed between `A` and `B` equals `N` |
| `[evidence: diff A..B touches PATH]` | Relative path `PATH` changed in `A..B` |
