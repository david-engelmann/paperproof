# Exit Codes, Formats & CI

`paperproof` maps every run deterministically to a small set of exit codes following `DECISIONS.md` D5.

## Exit Code Precedence

| Exit Code | Meaning | Precedence Tier |
| --- | --- | --- |
| `0` | Every checked (or trusted extracted) claim verified `OK` | Passing |
| `1` | Claim contradicted evidence on disk (or `anneal` crate/module overclaim on `selected_unit_verified`) | Highest failure (`1 > 3 > 2`) |
| `3` | Required evidence missing from bundle, or undisclosed `anneal` taint / `none` sandbox / `excluded_items` | Second failure (`3 > 2`) |
| `2` | Malformed claim line, escaping path, or invalid / duplicate-key / wrong-`schema_version` `anneal` JSON receipt | Lowest failure |
| `64` | Invalid CLI usage | CLI error |
| `66` | Report or bundle unreadable | CLI error |

Provisional classes in `extract` are always reported in output but never move the exit code on their own.

## Output Formats

Pass `--format` to `verify` or `extract`:

- `--format text` (default): Human-readable claim lines plus summary counts and the mandatory `INV-7` semantic boundary note.
- `--format json` (or `--json`): Machine-readable report including report SHA-256 digest, claim status counts, and semantic boundary string.
- `--format markdown` (also `md`): GitHub PR summary Markdown table.
- `--format sarif`: SARIF `2.1.0` results suitable for GitHub Code Scanning uploads.
- `--format github`: GitHub Actions `::error file=...,line=...::` workflow commands.

## Composite GitHub Action

Use `david-engelmann/paperproof@v0.3.0` inside CI workflows:

```yaml
- uses: david-engelmann/paperproof@v0.3.0
  with:
    report: REPORT.md
    bundle: evidence-bundle
    mode: verify
    format: github
```
