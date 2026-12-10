# crosscheck

Crosscheck reads the claims out of an agent's work report and recomputes each one from the evidence bundle the report cites, failing the run on any claim it cannot verify.

[![CI](https://github.com/david-engelmann/paperproof/actions/workflows/ci.yml/badge.svg)](https://github.com/david-engelmann/paperproof/actions/workflows/ci.yml)

An agent finishes a job and hands over a report full of claims. This
file says so. That count is 397. That pull request merged at this
head. Crosscheck checks those claims against the evidence the report
cites. It runs no command the report names, uses no model and no
network, and the same report and the same bundle always produce the
same verdict.

![crosscheck verifying the quickstart report, then the same report with one wrong count](docs/media/quickstart.svg)

## Run it in 30 seconds

The repository ships a small synthetic report and its evidence bundle
under examples/quickstart. Build the workspace first.

```sh
cargo build
```

Then verify the report.

```console
$ ./target/debug/crosscheck verify examples/quickstart/report.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: OK count 3
line 8: OK sha256 matches
claims checked: 4, not verified: 0, exit 0
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The second report in the same directory differs by one line. It claims
the checklist has four steps, and the file holds three.

```console
$ ./target/debug/crosscheck verify examples/quickstart/report-wrong.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: CONTRADICTED report says 4, recomputed 3
line 8: OK sha256 matches
claims checked: 4, not verified: 1, exit 1
Note: crosscheck proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The build needs the Rust toolchain pinned in rust-toolchain.toml. The
examples/quickstart/README.md file explains each claim line.

The [examples index](examples/README.md) runs the other claim kinds the
same way. It covers test log tallies and host records, git claims over
a bundled repository, the extract mode on a report with no markers, and
the JSON and attestation output.

To put the binary on your PATH instead, install it from the clone.

```sh
cargo install --path crates/crosscheck-cli
```

## What it covers and what it does not

| Crosscheck does | Crosscheck does not |
| --- | --- |
| Check that a quoted span exists word for word in the file it cites | Judge whether the span supports the sentence it is attached to |
| Recompute stated hashes, sizes, and counts from the bundle | Run any command the report names |
| Resolve cited commits, ancestry, and diff scope in the bundled repository | Fetch anything from the network or call a model |
| Read pull request and CI state from records the bundle carries | Query a code host live |
| Fail the run on any claim it cannot check, unless the report declared it unchecked | Pass a claim because its evidence is missing |
| Print the verdict as an unsigned in-toto Statement or DSSE envelope | Sign the statement for you |

## What it does

You give crosscheck two things. The first is a work report, a
Markdown document written by an agent at the end of a job. The
second is an evidence bundle, a directory holding the files the
report cites, the records it relies on, and the repository behind
it. Crosscheck reads the claims out of the report and recomputes
each one from the bundle. A quoted span must exist word for word
in the file it cites. A stated hash must match the file on disk. A
stated count must come out the same when the artifact is recounted.
A cited commit must resolve in the repository, and a claimed
ancestry or diff scope must hold in its history. Any claim that
cannot be checked this way fails the run unless the report declared
that claim unchecked itself, in which case the declaration is
printed for the reader.

One limit is stated plainly. Crosscheck proves that a quoted span
exists and that a number recomputes. It does not prove that a span
supports the sentence it is attached to. That judgment stays with
the reader.

## How it is used

```
crosscheck verify report.md --bundle ./bundle
```

The exit code is the verdict. Zero means every checkable claim
verified. One means at least one claim is contradicted by the
evidence. Two means the report or the bundle is malformed. Three
means at least one claim needs evidence the bundle does not carry.
The printed output names every claim, what kind of claim it is, and
what the evidence said.

A claim in a marked report is a line that begins with `- CLAIM:` and
ends with one evidence marker, such as `[evidence: exists PATH]`,
`[evidence: quote "SPAN" in PATH]`, `[evidence: count "PATTERN" in PATH == N]`,
or `[evidence: commit SHA]`. The full list of marker forms stands at
the top of crates/crosscheck-core/src/lib.rs.

The extract mode, `crosscheck extract report.md --bundle ./bundle`,
audits reports that carry no markers. Adding --json to either mode
prints the verdict as JSON. Adding --attest to either mode prints the
verdict as an in-toto Statement instead. The statement is unsigned and
reproducible byte for byte from the same report and bundle, ready for
the caller to wrap and sign with their own tooling. Adding
--attest-dsse prints the same statement already wrapped in a DSSE
envelope with an empty signatures array, for callers who would rather
sign than wrap.

## The verdict viewer

The web directory holds a verdict viewer, a Next.js app that
renders one real work report checked claim by claim against its
evidence bundle, every claim shown with its verdict and the
evidence behind it. It is showcase material for the tool. The tool
itself is the command line above.

## Current state

Every claim kind in the design is built and gated. Through the
marker convention a report can claim existence, size, content
hash, a quoted span, and a recomputed count, and each is checked
against the file it cites. Commit resolution, ancestry, and diff
scope run against the repository a bundle carries. Recorded run
facts are read from the logs a report cites, and pull request and
CI state are read from the host records a bundle carries.

A second mode audits reports that carry no markers at all.
Extraction finds the claims in unmarked prose and checks each one
against whatever the bundle can answer, and a claim the bundle
cannot answer is unverifiable. Extraction was measured before it
was trusted, on four frozen corpora of real agent reports with
every extracted claim scored by hand against a two percent false
positive bar. Explicit pull request references, short and full
commit references, full content hashes, and run tallies measured
at or under the bar and are trusted. Bare pull request references
and counts sit in the provisional band above it, so they are
extracted and printed as provisional and never fail a run on
their own. A fourth corpus split reports by whether they quote
an issue tracker and found the bare form clean in the other
kinds of report and wrong throughout that one. Sizes and quotes
measured too far above the bar and are not extracted.

Verdicts export as in-toto Statements under --attest, and as
DSSE envelopes under --attest-dsse, with the records behind a
verdict pinned by their own digests inside the statement. The
decision record stands in DECISIONS.md and the measurement
record in the docs directory.

## Related tools

These tools each cover one part of an agent run's record.

| Tool | What it covers |
| --- | --- |
| [flighttape](https://github.com/david-engelmann/flighttape) | Records every agent run as one tape of events, tool calls, diffs, spend, timings, and outcome |
| [badbatch](https://github.com/david-engelmann/badbatch) | Stamps the artifacts a run leaves behind and walks the stamp graph to list what a bad batch touched |
| [secondtake](https://github.com/david-engelmann/secondtake) | Compares runs from before and after a setup change and proposes keep, tune, or revert |
| [recognitio](https://github.com/david-engelmann/recognitio) | Pulls a pull request or commit range into one verified review packet |

## Documentation

The [docs index](docs/README.md) lists the invariants, the design
records, the extraction measurement records, and how to build the
crate documentation. The [examples index](examples/README.md) lists
every runnable example. `cargo doc --workspace --no-deps --open`
builds the rustdoc comments into browsable crate docs.

## License

Licensed under either of MIT or Apache-2.0 at your option.
