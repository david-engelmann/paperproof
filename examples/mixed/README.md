# Mixed verdict

A short report that is right about the ledger file, its wording, and
its digest, wrong about the number of line items, and unable to show a
receipt the bundle does not carry. The ledger on disk has two line
items, not three, and there is no receipt.txt in the bundle.

| File | What it is |
| --- | --- |
| report.md | Five file claims about the ledger and a missing receipt |
| bundle/ledger.txt | The ledger the report cites |

Run from the repository root after `cargo build`.

```console
$ ./target/debug/paperproof verify examples/mixed/report.md --bundle examples/mixed/bundle
line 6: OK exists
line 7: OK span found verbatim
line 8: CONTRADICTED report says 3, recomputed 2
line 9: OK sha256 matches
line 10: UNVERIFIABLE cited file missing
claims checked: 5, not verified: 2, exit 1
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The run exits 1 because one claim is contradicted. The missing receipt
is unverifiable and is counted in "not verified" as well. A missing
file is never treated as a pass.
