# Why a report needs a second check

This brief is a short talking point for the tool. Every command below
was run from the repository root after `cargo build`. The output is
the real output of that command.

## The problem

An agent finishes a job and hands over a report full of claims. A
checklist is said to have three steps. A pull request is said to have
merged. A file is said to be the reviewed version. A reader who
accepts those claims without looking at the evidence can ship a wrong
count or a missing file.

## Why it matters now

Agent reports are becoming the handoff between a run and a review.
The evidence those reports cite already sits on disk in a bundle.
Checking the claims is a mechanical step that does not need a model
or a network, and the same report and the same bundle always produce
the same verdict.

## How it works

You give crosscheck a work report and an evidence bundle. It reads
each claim and recomputes it from the bundle. A quoted span must exist
word for word in the file it cites. A stated hash must match the file
on disk. A stated count must come out the same when the artifact is
recounted. A cited commit must resolve in the repository the bundle
carries. The tool does not judge whether a span supports the sentence
it is attached to, and it does not fetch anything from the network.

The exit code is the verdict. 0 means every checkable claim verified.
1 means at least one claim is contradicted. 2 means the report or
bundle is malformed. 3 means at least one claim needs evidence the
bundle does not carry.

## What a measured run shows

The committed examples, plus the mixed example added with this brief,
were all run at the same head. The counts below are taken from those
runs only.

The honest quickstart report has four file claims, and all four
verify.

```console
$ ./target/debug/crosscheck verify examples/quickstart/report.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: OK count 3
line 8: OK sha256 matches
claims checked: 4, not verified: 0, exit 0
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The second quickstart report differs by one line. It claims the
checklist has four steps, and the file holds three. The run exits 1.

```console
$ ./target/debug/crosscheck verify examples/quickstart/report-wrong.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: CONTRADICTED report says 4, recomputed 3
line 8: OK sha256 matches
claims checked: 4, not verified: 1, exit 1
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The records example checks five claims against a test log, a pull
request record, and a CI record. All five verify, and the run exits 0.

```console
$ ./target/debug/crosscheck verify examples/records/report.md --bundle examples/records/bundle
line 5: OK passed recorded as 12
line 6: OK failed recorded as 0
line 7: OK exit recorded as 0
line 8: OK record shows the pull request merged
line 9: OK record shows the run success
claims checked: 5, not verified: 0, exit 0
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

A second records report asks for a pull request and a skipped-test
tally the bundle does not carry. Two of three claims are unverifiable,
and the run exits 3. A missing record is not treated as a pass.

```console
$ ./target/debug/crosscheck verify examples/records/report-gaps.md --bundle examples/records/bundle
line 5: OK record shows the pull request merged
line 6: UNVERIFIABLE cited file missing
line 7: UNVERIFIABLE cited log records no skipped tally
claims checked: 3, not verified: 2, exit 3
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The extract mode reads a report with no evidence markers. On the
committed unmarked report, against the records bundle, it extracts
five claims. Two trusted claims cannot be answered, and the run
exits 3.

```console
$ ./target/debug/crosscheck extract examples/unmarked/report.md --bundle examples/records/bundle
line 3: pr trusted OK bundled record records/pr-41.json shows state closed, merged true
line 4: tally trusted OK bundle log logs/gate.log records 12 passed
line 4: tally trusted OK bundle log logs/gate.log records 0 failed
line 5: commit trusted UNVERIFIABLE bundle carries no repository
line 5: pr trusted UNVERIFIABLE bundle carries no record for PR 43
claims extracted: 5, trusted not verified: 2, exit 3
Note: extraction checks the claim classes the measurements support, each at its measured standing. The marker convention remains the complete path, and a claim the bundle cannot answer is unverifiable, not false.
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The git example is built by a script, then verified. Five claims are
checked. The last one is contradicted, and the run exits 1. That
captured session is in [examples/git/README.md](../examples/git/README.md).

The mixed example puts a passing digest, a contradicted count, and a
missing file in one report. Five claims are checked, two are not
verified, and the run exits 1.

```console
$ ./target/debug/crosscheck verify examples/mixed/report.md --bundle examples/mixed/bundle
line 6: OK exists
line 7: OK span found verbatim
line 8: CONTRADICTED report says 3, recomputed 2
line 9: OK sha256 matches
line 10: UNVERIFIABLE cited file missing
claims checked: 5, not verified: 2, exit 1
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The [examples index](../examples/README.md) lists every runnable
example and the command that produced its captured output.
