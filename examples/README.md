# Examples

Each directory holds a synthetic report and the evidence it cites, small
enough to read in full. Run every command from the repository root
after `cargo build`. The output shown in each README is captured from a
real run.

| Directory | What it shows | Exit |
| --- | --- | --- |
| [quickstart](quickstart/README.md) | File claims, a quoted span, a recomputed count, and a content hash | 0, then 1 |
| [records](records/README.md) | Test log tallies, a pull request record, a CI record, and claims the bundle cannot answer | 0, then 3 |
| [git](git/README.md) | Commit, ancestry, and diff claims over a repository built by a script | 1 |
| [unmarked](unmarked/README.md) | The extract mode over a report with no evidence markers | 3 |
| [mixed](mixed/README.md) | A single report with a passing digest, a contradicted count, and a missing file | 1 |
| [anneal](anneal/README.md) | Offline `google/anneal` Receipt Schema v3 checks (pass, overclaim, taint, exclusions, failed) | 0, 1, 3 |

The exit code is the verdict. 0 means every checkable claim verified, 1
means at least one claim is contradicted, 2 means the report or bundle
is malformed, and 3 means at least one claim needs evidence the bundle
does not carry.

## Machine-readable output

Adding `--json` prints the same verdict as one JSON object.

```console
$ ./target/debug/paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle --json
{"claims":[{"line":5,"status":"OK","detail":"exists"},{"line":6,"status":"OK","detail":"span found verbatim"},{"line":7,"status":"OK","detail":"count 3"},{"line":8,"status":"OK","detail":"sha256 matches"}],"claims_checked":4,"exit_code":0}
```

Adding `--attest` prints it as an unsigned in-toto Statement, with the
report pinned by its SHA-256 digest and each claim with its spec. The
same report and bundle give the same bytes on every run, so the
statement can be signed with the caller's own tooling. `--attest-dsse`
wraps that statement in a DSSE envelope with an empty signatures array.
[ATTESTATION-EXPORT.md](../docs/ATTESTATION-EXPORT.md) describes both
shapes.

```console
$ ./target/debug/paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle --attest
{"_type":"https://in-toto.io/Statement/v1","subject":[{"name":"examples/quickstart/report.md","digest":{"sha256":"8fa3b5d53ab813b759121091d9e5dd4cb35420ca5632cd09037ea2859747dceb"}}],"predicateType":"https://github.com/david-engelmann/crosscheck/attestation/verdict/v1","predicate":{"tool":{"name":"paperproof","version":"0.3.0"},"mode":"verify","exitCode":0,"summary":{"verified":4,"contradicted":0,"unverifiable":0,"malformed":0},"claims":[{"line":5,"spec":"exists notes.txt","status":"OK","detail":"exists"},{"line":6,"spec":"quote \"changelog updated\" in notes.txt","status":"OK","detail":"span found verbatim"},{"line":7,"spec":"count \"^- \" in notes.txt == 3","status":"OK","detail":"count 3"},{"line":8,"spec":"sha256 notes.txt == 121cc6cbe26f38bdb6b09b66e3e026b072d5d54e97c1737872a8f60093c31bd1","status":"OK","detail":"sha256 matches"}],"limit":"Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to."}}
```
