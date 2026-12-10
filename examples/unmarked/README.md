# Extract mode on an unmarked report

Most agent reports carry no evidence markers. The extract mode reads
the claims out of plain prose and checks each one against whatever the
bundle can answer. This example reuses the bundle from examples/records.

| File | What it is |
| --- | --- |
| report.md | Three sentences of prose with a pull request, a test tally, a second pull request, and a commit |

From the repository root, after `cargo build`, run the extract mode.

```console
$ ./target/debug/paperproof extract examples/unmarked/report.md --bundle examples/records/bundle
line 3: pr trusted OK bundled record records/pr-41.json shows state closed, merged true
line 4: tally trusted OK bundle log logs/gate.log records 12 passed
line 4: tally trusted OK bundle log logs/gate.log records 0 failed
line 5: commit trusted UNVERIFIABLE bundle carries no repository
line 5: pr trusted UNVERIFIABLE bundle carries no record for PR 43
claims extracted: 5, trusted not verified: 2, exit 3
Note: extraction checks the claim classes the measurements support, each at its measured standing. The marker convention remains the complete path, and a claim the bundle cannot answer is unverifiable, not false.
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

Each row names the claim class and its trust standing. A trusted class
measured at or under a two percent false positive rate and can move
the exit code. A provisional class is printed but never fails a run on
its own. The bundle carries no repository and no record for pull
request 43, so those two claims are unverifiable and the run exits 3.
The measurements behind each class stand in the [docs index](../../docs/README.md).
