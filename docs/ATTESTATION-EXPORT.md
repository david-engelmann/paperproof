# Design note: verdict export in attestation shape

Status: written 2026-11-23 as a design note under the
applicability audit charge of the same date, and built
since: the export the same day (DECISIONS.md D19) and the
envelope half on 2026-11-29 (D22). The sentences below are
the note's log, kept in the order they were written. No
build was charged by this note itself. Main reviews it
before any build.
Reviewed and accepted by Main on 2026-11-23, with the open
choice ruled as proposed in the section below (no wall-clock
timestamp in the predicate; signing stays the caller's
step). A build charge waits until the M4 checkpoint closes
and the v2 measurement lands, so the export is built once
over the settled verdict shape. Built 2026-11-23 as DECISIONS.md
D19 records, once both preconditions stood met. Amended the
same day on Main's ruling: the subject digest is computed
from the report bytes, as the statement section now reads;
the original wording read it from the bundle manifest.
The envelope half was built 2026-11-29 as DECISIONS.md
D22 records, under the standards census charge of the
same day (census items 39 and 41).

## The idea

A paperproof verdict today lives in the terminal and in the
tool's own JSON output. An optional export renders the same
verdict as an in-toto Statement, so it can be wrapped in a
DSSE envelope and travel inside the attestation format the
rest of the ecosystem already verifies, through SLSA tooling
and Sigstore. The export is a rendering of the verdict, not
a new verdict path. Nothing about how a verdict is produced
changes, and the export is off unless asked for.

## The statement

The exported statement has the standard in-toto v1 shape.
The subject is the report, named as the caller names it and
digested with the SHA-256 of its bytes, computed by the tool
from the report it was given. The digest is computed rather
than read from the bundle manifest on purpose. Anyone
holding the report can recompute it and confirm the
statement is about the report in their hands, while a
digest taken from a manifest would ask the reader to trust
the manifest in order to learn whether to trust the report.
The predicate type is ours, versioned, and
hosted where we control it:

`https://github.com/david-engelmann/crosscheck/attestation/verdict/v1`

The type is an identifier, not a location: it keeps its
form across the repository's rename to paperproof, and a
changed predicate shape would be a new version of the
type, not a renamed one (DECISIONS.md D22).

The predicate body carries the verdict:

- `tool` is the paperproof name and version that produced it.
- `mode` is `verify` or `extract`.
- `exitCode` is the D5 exit code, carried as data.
- `summary` is the claim counts by status. In extract mode the
  counts split by trust, trusted and provisional.
- `claims` lists one entry per claim, in line order, with the
  line, the marker spec in verify mode or the class and trust
  in extract mode, the status, and the detail text the CLI
  printed.
- `bundle` is the bundle manifest digest and, when the bundle
  carries a repository, the git head the git claims resolved
  against. This pins the evidence set the verdict rested on
  without making the bundle itself a subject.
- `limit` is the semantic limit line, carried verbatim, so the
  attestation cannot be read as claiming more than the tool
  claims.

## The D14 record mapping

Claims checked against bundled host records cite the record
in an `evidence` entry on the claim, and the flat D14 fields
carry over unchanged:

- A pull request claim maps its record as the record path
  (`records/pr-N.json`), the record file's own SHA-256, and
  the record's `number`, `state`, and `merged` fields.
- A CI claim maps its record as the record path, the record
  file's SHA-256, and the record's `head_sha`, `status`, and
  `conclusion` fields.

Digests of the record files are included so the attestation
pins the exact record bytes the verdict rested on, not just
the values read from them.

## The envelope and signing

Wrapping is the standard DSSE shape, with payload type
`application/vnd.in-toto+json` and the statement carried as
the base64 payload. Paperproof emits the unsigned statement
on --attest. Built 2026-11-29 as DECISIONS.md D22 records,
it also emits the envelope itself on --attest-dsse: exactly
the three DSSE fields, the payload holding the exact
Statement bytes --attest renders for the same run, and the signatures array
empty. Signing is the caller's step, with the caller's keys or
Sigstore identity, using standard tooling. Key management
belongs to the auditor, not to this tool, and a signature
paperproof cannot make is not one it should fake. A consumer
verifies the envelope and the predicate type with the usual
tooling, then reads the verdict from the predicate. The exit
code's meaning stays paperproof's own; verifiers of the
envelope learn that the verdict was made and by whom, and
the predicate tells them what it was.

## The SLSA level question, recorded

The standards census of 2026-11-29 asked whether the
verdict exports should carry an SLSA-style level claim.
They should not, and none does. SLSA levels grade how a
build was produced; a paperproof verdict is a check of a
report against evidence, produced by running the tool,
and it asserts nothing about a production process a level
could grade. The predicate already carries what a reader
needs instead: the tool and its version, the mode, the
exit code, and the evidence pins the verdict rested on.
The levels language stays read-only awareness for this
tool, recorded here as the census charged, with no build
behind it.

## One choice, stated for review

The predicate carries no wall-clock timestamp. A paperproof
verdict is a pure function of the report, the bundle, and
the tool version, and the export keeps that property: the
same verdict exports byte-identically every time. A runner
that needs a time can stamp the envelope layer, outside the
predicate. This is the one place the shape departs from
provenance practice, and it is deliberate.

## What stays unchanged

The marker convention is untouched. The D14 record shapes
are untouched; the export reads them, it does not revise
them. The exit-code contract is untouched, and the plain
text and JSON outputs are untouched. The export adds one
rendering beside them, and a verdict that cannot be produced
today cannot be exported either.

## Kinship

Perishables holds the matching charge for its re-execution
verdicts. The shared part is the envelope and the discipline
of a versioned predicate type of our own. The predicates
differ, because the verdicts differ, and neither tool's
export waits on the other's.

The vendor semantic layers hold the enterprise analogue, as
the applicability audit's same-day addendum records.
Databricks Genie spaces carry ground-truth question and SQL
benchmark pairs in their serialized form, runnable through
the platform's own API, and Snowflake semantic views carry
verified queries with verified-at timestamps in theirs. Both
are stored sets of claims about executed behavior, kept
beside the thing they describe and checkable by running
them. A paperproof verdict predicate is the same shape at
report scale: claims that were executed against evidence,
with the outcome recorded. Those ground-truth sets are
the precedent for what a predicate about executed claims
looks like at platform scale, and this paragraph is the
kinship noted, as charged.
