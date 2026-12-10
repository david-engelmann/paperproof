# Run log and record claims

A report whose claims rest on a test log and on the host records a
bundle carries. Nothing here
comes from a real run.

| File | What it is |
| --- | --- |
| report.md | Five claims, about the test log, a merged pull request, and a CI run |
| report-gaps.md | Three claims, two of which the bundle cannot answer |
| bundle/logs/gate.log | A test log with a failed run followed by a clean one |
| bundle/records/pr-41.json | The host record for pull request 41 |
| bundle/records/ci-3f9a1c07d2b4e6f8a0c1e3d5b7f9a2c4e6d8b0f1.json | The host record for the CI run on that head |

A run claim reads the last tally of its fact in the cited log, so the
failed first attempt in gate.log does not count against the clean one
after it. A pull request claim reads `records/pr-N.json` and a CI claim
reads `records/ci-SHA.json`. Paperproof never asks a code host.

From the repository root, after `cargo build`, run both reports.

```console
$ ./target/debug/paperproof verify examples/records/report.md --bundle examples/records/bundle
line 5: OK passed recorded as 12
line 6: OK failed recorded as 0
line 7: OK exit recorded as 0
line 8: OK record shows the pull request merged
line 9: OK record shows the run success
claims checked: 5, not verified: 0, exit 0
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The second report claims a pull request the bundle holds no record for,
and a skipped count the log never states. Neither claim is false on the
evidence. Both are unverifiable, and the run exits 3.

```console
$ ./target/debug/paperproof verify examples/records/report-gaps.md --bundle examples/records/bundle
line 5: OK record shows the pull request merged
line 6: UNVERIFIABLE cited file missing
line 7: UNVERIFIABLE cited log records no skipped tally
claims checked: 3, not verified: 2, exit 3
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```
