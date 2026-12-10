# Extraction & Corpus Precision

Most real agent work reports are plain Markdown prose without `- CLAIM:` markers. `paperproof extract` parses plain prose and evaluates only claim classes backed by empirical measurement.

## Trust Standing Rule (DECISIONS.md D17 & D21)

Every extracted claim carries one of two trust standings:

- **`trusted`**: Classes measured at `<= 2.0%` false positive rate across frozen held-out corpora. Contradictions and unverifiable claims in `trusted` classes move the process exit code (`1` or `3`).
- **`provisional`**: Classes slightly above threshold or context-sensitive. Printed for human reviewers, never fail a run on their own.

High-noise patterns observed in early development (`size` `12.9-36.7%` FPR and unmarked `quote` `69.6%` FPR) are intentionally excluded.

## Empirical Validation Summary

| Evaluation Set | Scope | Key False-Positive & Outcome Findings |
| --- | --- | --- |
| Corpus v0 (`M1-RESULTS`) | 24 reports, 238,077 bytes, 831 claims | `pr explicit` 0.0% (0/43), `gitsha` 0.0% (0/29), `hash256` 0.0% (0/4), `tally` 1.7% (2/117), `commit` 3.7% (4/107), `count` 6.9% (17/247), `size` 36.7% (58/158), `pr-bare` 39.8% (41/103), `quote` 69.6% (16/23) |
| Corpus v1 (`M2-EXTRACTION-V1`) | 24 reports, 264,736 bytes, 726 claims | `pr` 0.6% (1/172; explicit 0/81, bare 1/91), `gitsha` 0.0% (0/23), `hash256` 0.0% (0/1), `commit` 1.7% (3/174), `tally` 3.7% (9/246), `count` 7.9% (7/89), `size` 23.8% (5/21) |
| Corpus v2 (`M3-EXTRACTION-V2`) | 24 reports, 368,434 bytes, 1,138 claims | `tally` 0.3% (1/377, restored to trusted), `commit` 0.6% (2/331), `gitsha` 0.0% (0/49), `hash256` 0.0% (0/14), `count` 2.8% (3/106, provisional), `size` 12.9% (8/62, dropped), `pr merged` 15.6% (31/199, motivating explicit vs bare split) |
| Corpus v3 (`EXTRACTION-V3`) | 35 reports, 364,726 bytes, 694 claims | `pr explicit` 0.0% (0/36), `commit` 0.0% (0/149), `gitsha` 0.0% (0/36), `hash256` 0.0% (0/4), `tally` 0.0% (0/168), `count` 2.6% (4/153, provisional), `pr bare` 26.1% (18/69: 0/51 across non-audit Strata, 18/18 in issue-audit stratum) |
| **Frozen Corpora Total** | **107 reports, 3,389 claims** | **5 trusted classes (`pr` explicit, `gitsha`, `hash256`, `tally`, `commit`); `count` and `pr bare` provisional** |
| **Live Fleet Field Runs** | **72 real agent field runs** | **Over 1,335 claims extracted; 0 contradicted** |
