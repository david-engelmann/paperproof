# in-toto & DSSE Attestations

`paperproof` exports deterministic provenance statements following `in-toto` v1 (`https://in-toto.io/Statement/v1`) wrapped optionally in Dead Simple Signing Envelope (DSSE) JSON.

## Immutable D22 `PREDICATE_TYPE`

Per `DECISIONS.md` D22, the attestation predicate URI remains permanently stable across the `paperproof` rename so downstream policy verifiers never break:

```text
https://github.com/david-engelmann/crosscheck/attestation/verdict/v1
```

## Generating Statements & DSSE Envelopes

```sh
# Emit in-toto v1 Statement JSON
paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle --attest

# Emit unsigned DSSE envelope wrapping the deterministic Statement
paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle --attest-dsse
```

Notice `paperproof` intentionally leaves `"signatures": []` unsigned in `--attest-dsse` so downstream signing pipelines (such as Sigstore `cosign` or KMS signers) sign the exact canonical PAE payload without baking ambient timestamps or key state into `paperproof` (`INV-4`).

Every attestation embeds `predicate.limit` preserving the `INV-7` semantic boundary verbatim inside machine-verifiable JSON.
