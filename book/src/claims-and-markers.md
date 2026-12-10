# Claims & Marker Grammar

Every verified claim line in a marked Markdown report follows one explicit structural rule:

1. The line begins with `- CLAIM:`.
2. The line ends with exactly one trailing bracketed marker: `[evidence: ...]`.

Anything else on a `- CLAIM:` line (zero markers, multiple trailing markers, unknown marker keywords, or escaping paths) fails closed as `Malformed` (`exit 2`). Non-claim Markdown lines outside `- CLAIM:` are ignored by `verify`.

## All 12 Supported Evidence Markers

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

### Bundled Git Claims

| Marker Syntax | What `paperproof` Checks |
| --- | --- |
| `[evidence: commit SHA]` | Hex commit SHA resolves inside bundled `repo/` |
| `[evidence: ancestor A of B]` | Commit `A` is an ancestor of commit `B` |
| `[evidence: diff A..B files == N]` | File count changed between `A` and `B` equals `N` |
| `[evidence: diff A..B touches PATH]` | Relative path `PATH` changed in `A..B` |
