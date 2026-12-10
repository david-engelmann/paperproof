# Quickstart example

A synthetic report and the evidence bundle it cites, small enough to
read in full. Nothing here comes from a real run.

| File | What it is |
| --- | --- |
| report.md | A work report with four claims, each ending in one evidence marker |
| report-wrong.md | The same report with one count changed from 3 to 4 |
| bundle/notes.txt | The one file both reports cite |

The four claims in report.md each ask for a different check.

| Line | Marker | What paperproof recomputes |
| --- | --- | --- |
| 5 | `exists notes.txt` | The file is present inside the bundle |
| 6 | `quote "changelog updated" in notes.txt` | The span appears word for word in the file |
| 7 | `count "^- " in notes.txt == 3` | Lines starting with a dash and a space, counted again |
| 8 | `sha256 notes.txt == 121cc6cb...` | The SHA-256 digest of the file on disk |

From the repository root, after `cargo build`, run the first report.

```console
$ ./target/debug/paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: OK count 3
line 8: OK sha256 matches
claims checked: 4, not verified: 0, exit 0
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

Then run the report with the wrong count.

```console
$ ./target/debug/paperproof verify examples/quickstart/report-wrong.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: CONTRADICTED report says 4, recomputed 3
line 8: OK sha256 matches
claims checked: 4, not verified: 1, exit 1
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The first exits 0 and the second exits 1, because line 7 is
contradicted. Editing bundle/notes.txt changes the digest, so line 8
then comes out contradicted in both reports.
