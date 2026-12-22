<div align="center">

<a href="https://david-engelmann.github.io/paperproof/">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/paperproof-lockup-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/media/paperproof-lockup-light.svg">
    <img src="docs/media/paperproof-lockup-dark.svg" alt="paperproof logo" width="460">
  </picture>
</a>

<br>

[![CI](https://img.shields.io/github/actions/workflow/status/david-engelmann/paperproof/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/david-engelmann/paperproof/actions/workflows/ci.yml)
[![Docs & Verdict Studio](https://img.shields.io/github/actions/workflow/status/david-engelmann/paperproof/docs.yml?branch=main&style=flat-square&label=Handbook%20%2B%20WASM%20Studio)](https://david-engelmann.github.io/paperproof/)
[![Crates.io](https://img.shields.io/crates/v/paperproof?style=flat-square)](https://crates.io/crates/paperproof)
[![docs.rs](https://img.shields.io/docsrs/paperproof-core?style=flat-square)](https://docs.rs/paperproof-core)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square)](LICENSE)
[![Runtime Deps](https://img.shields.io/badge/runtime%20deps-0%20(std%20only)-10b981?style=flat-square)](Cargo.toml)
[![Rust 1.91+](https://img.shields.io/badge/rust-1.91%2B-orange?style=flat-square)](Cargo.toml)

<p>
  <a href="#install-v030">Install</a> ·
  <a href="https://david-engelmann.github.io/paperproof/playground/">WASM Verdict Studio</a> ·
  <a href="#60-second-quickstart">60-Second Quickstart</a> ·
  <a href="#empirically-measured-extraction">Empirical Corpora</a> ·
  <a href="https://david-engelmann.github.io/paperproof/">Handbook</a> ·
  <a href="#mcp-server--agent-plugins">MCP & Plugins</a> ·
  <a href="#release-benchmarks">Benchmarks</a>
</p>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/hero-light.svg">
  <img src="docs/assets/hero-dark.svg" alt="paperproof deterministic offline verifier architecture" width="900">
</picture>

</div>

---

**`paperproof` checks every mechanical claim in an AI agent or operator work report against an isolated evidence bundle before anyone signs off.** Zero runtime dependencies, zero network access, zero execution of report targets, and strict fail-closed exit codes (`0` verified, `1` contradicted, `2` malformed, `3` unverifiable).

Try it in your browser with zero install in the **[WASM Verdict Studio](https://david-engelmann.github.io/paperproof/playground/)**, or read the **[12-Chapter Operator Handbook](https://david-engelmann.github.io/paperproof/)**.

| What `paperproof` proves | What `paperproof` does NOT prove |
| --- | --- |
| Cited files exist inside the contained bundle (`INV-5`: no `..`, no absolute paths, no symlinks) | Semantic entailment (whether a real verbatim quote actually supports the prose attached to it, `INV-7`) |
| Quotes, byte sizes, literal counts, SHA-256 digests, test-log tallies, PR/CI JSON snapshots, and git commit/diff claims match disk | Live upstream API/CI state (it never calls the network, `INV-2`) |
| `google/anneal` Receipt Schema v3 snapshots parse strictly (no duplicate keys, unknown schema, or missing fields), match source digests, disclose taint/exclusions, and do not overclaim `selected_unit_verified` as whole-crate verification | Re-running Lean 4, `cargo anneal`, tests, or any command mentioned in the report (`INV-1`) |
| Deterministic, unsigned `in-toto` v1 Statements and DSSE envelopes (`INV-4`) | Cryptographic signing (sign emitted DSSE envelopes with your own KMS/Sigstore/Cosign key) |

## Live CLI Walkthrough

<div align="center">
  <img src="docs/media/demo.gif" alt="paperproof CLI demo catching wrong count, verifying host records, gating unmarked prose, and exporting an in-toto Statement" width="880">
</div>

Real output captured from the `paperproof` binary across four scenarios: catching a fabricated item count + missing receipt in `examples/mixed` (`exit 1`), verifying test logs + bundled `records/*.json` in `examples/records` (`exit 0`), gating unmarked agent prose via `extract` (`exit 3`), and emitting a deterministic `in-toto` v1 Statement (`--attest`).

## How It Works

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/how-it-works-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/media/how-it-works-light.svg">
    <img src="docs/media/how-it-works-dark.svg" alt="paperproof four-stage offline verification pipeline" width="880">
  </picture>
</div>

| Claim Class | Marked Form (`- CLAIM: ...`) | How `paperproof` Verifies It |
| --- | --- | --- |
| **File existence & size** | `[evidence: exists PATH]`, `[evidence: size PATH == N]` | Validates bundle containment (`INV-5`: no `..`, no `/`, no symlinks) and checks exact file length |
| **Verbatim quote & digest** | `[evidence: quote "SPAN" in PATH]`, `[evidence: sha256 PATH == HEX]` | Confirms exact byte span appears on disk and matches SHA-256 hex digest |
| **Literal / prefix count** | `[evidence: count "^- " in PATH == N]` | Counts literal matches (with optional `^` line-start anchor) in linear time, zero regex ReDoS |
| **Test log tallies** | `[evidence: run FACT in PATH == N]` | Reads the last `passed`, `failed`, `skipped`, or `exit` tally recorded in cited log (`D14`) |
| **Host PR & CI state** | `[evidence: pr N state == merged]`, `[evidence: ci SHA state == success]` | Reads flat bundled snapshots under `records/pr-N.json` and `records/ci-SHA.json`, never network |
| **Anneal Lean 4 receipt** | `[evidence: anneal NAME verdict == crate_verified\|selected_unit_verified\|failed]`, `assumptions == N`, `sandbox == linux_bwrap\|linux_landlock_seccomp`, `input PATH sha256 == HEX` | Reads `records/anneal-NAME.json` (`google/anneal` Schema v3) offline; catches crate/module overclaims on `selected_unit_verified` (`exit 1`), gates undisclosed taint/`none` sandbox/`excluded_items` (`exit 3`), and fails closed on unknown `schema_version`, duplicate JSON keys, or missing fields (`exit 2`). See [`examples/anneal/`](examples/anneal/README.md). |
| **Git commits & diffs** | `[evidence: commit SHA]`, `ancestor A of B`, `diff A..B files == N`, `touches PATH` | Runs read-only `git -C <bundle>/repo` subcommands against hex-validated commit IDs (`INV-1`) |

### Exit Codes (`D5`, precedence `1 > 3 > 2`)

| Exit Code | Meaning | Triggers |
| --- | --- | --- |
| `0` | Verified | All checked (or trusted extracted) claims match evidence on disk |
| `1` | Contradicted | Disk/log/record/receipt mismatch, or `anneal` crate/module overclaim against `selected_unit_verified` without naming selected units |
| `3` | Unverifiable | Missing file/log/record/repo, or `anneal` receipt with undisclosed `taint_reasons`, `elaboration_sandbox: "none"`, or `excluded_items` |
| `2` | Malformed | Missing/bad marker syntax, escaping path (`INV-5`), or invalid/duplicate-key/wrong-`schema_version`/incomplete `anneal` JSON receipt |
| `64` / `66` | CLI Usage / I/O | Invalid CLI flags (`64`) or unreadable input report/bundle directory (`66`) |

<br>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/semantic-boundary-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/media/semantic-boundary-light.svg">
    <img src="docs/media/semantic-boundary-dark.svg" alt="INV-7 semantic boundary diagram" width="880">
  </picture>
</div>

## Empirically Measured Extraction

Most agent reports arrive as unmarked prose without explicit `[evidence: ...]` tags. `paperproof extract` evaluates plain prose using only claim patterns measured across **four frozen held-out corpora (`107` reports, `3,389` hand-adjudicated claims)** plus **`72` live fleet field runs (over `1,335` claims extracted, `0` contradicted)**.

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/empirical-precision-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/media/empirical-precision-light.svg">
    <img src="docs/media/empirical-precision-dark.svg" alt="paperproof empirical extraction precision across 4 corpora and 72 field runs" width="880">
  </picture>
</div>

| Evaluation Corpus | Scope | Key False-Positive Measurements & Policy Effect |
| --- | --- | --- |
| **Corpus v0** (`M1-RESULTS`) | 24 reports, 238 KB, 831 claims | `pr explicit` 0.0% (0/43), `gitsha` 0.0% (0/29), `hash256` 0.0% (0/4), `tally` 1.7% (2/117), `commit` 3.7%, `size` 36.7%, `pr-bare` 39.8%, `quote` 69.6% |
| **Corpus v1** (`M2-EXTRACTION-V1`) | 24 reports, 265 KB, 726 claims | `pr` 0.6% (explicit 0/81), `gitsha` 0.0% (0/23), `hash256` 0.0% (0/1), `commit` 1.7% (3/174), `tally` 3.7% (9/246), `count` 7.9%, `size` 23.8% |
| **Corpus v2** (`M3-EXTRACTION-V2`) | 24 reports, 368 KB, 1,138 claims | `tally` 0.3% (1/377, restored to trusted), `commit` 0.6% (2/331), `gitsha` 0.0% (0/49), `hash256` 0.0% (0/14), `size` 12.9% (dropped), `pr merged` 15.6% (`D17` explicit/bare split) |
| **Corpus v3** (`EXTRACTION-V3`) | 35 reports, 365 KB, 694 claims | `pr explicit` 0.0% (0/36), `commit` 0.0% (0/149), `gitsha` 0.0% (0/36), `hash256` 0.0% (0/4), `tally` 0.0% (0/168), `count` 2.6% (provisional), `pr bare` 26.1% (0/51 non-issue vs 18/18 issue-audit) |
| **Live Fleet Field Runs** | 72 field runs (`docs/field-runs/`) | Over `1,335` claims extracted across real coding agent runs; `0` contradicted |

## Install `v0.3.0`

**macOS / Linux (SHA-256 verified shell installer):**

```sh
curl -fsSL https://raw.githubusercontent.com/david-engelmann/paperproof/v0.3.0/install.sh | sh
```

**Windows PowerShell (SHA-256 verified installer):**

```powershell
irm https://raw.githubusercontent.com/david-engelmann/paperproof/v0.3.0/install.ps1 | iex
```

**Homebrew:**

```sh
brew install https://raw.githubusercontent.com/david-engelmann/paperproof/main/packaging/homebrew/paperproof.rb
```

**Cargo / `cargo-binstall`:**

```sh
cargo binstall paperproof
# or compile directly from crates.io (zero runtime deps)
cargo install paperproof
```

**GitHub Action:**

```yaml
- uses: david-engelmann/paperproof@v0.3.0
  with:
    report: REPORT.md
    bundle: evidence-bundle
    mode: verify
    format: github
```

## 60-Second Quickstart

Run against the synthetic starter bundles shipped in [`examples/`](examples/README.md):

```console
$ paperproof verify examples/quickstart/report.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: OK count 3
line 8: OK sha256 matches
claims checked: 4, not verified: 0, exit 0
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

Change a claimed count from `3` to `4` in `examples/quickstart/report-wrong.md`, and verification fails closed with `exit 1`:

```console
$ paperproof verify examples/quickstart/report-wrong.md --bundle examples/quickstart/bundle
line 5: OK exists
line 6: OK span found verbatim
line 7: CONTRADICTED report says 4, recomputed 3
line 8: OK sha256 matches
claims checked: 4, not verified: 1, exit 1
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

Inspect any bundle before verifying (`inspect`), export structured outputs (`--format json|markdown|sarif|github`), or emit deterministic `in-toto` v1 / DSSE attestations (`--attest` / `--attest-dsse`):

```console
$ paperproof inspect --bundle examples/records/bundle
bundle: examples/records/bundle
files: 3
manifest: absent
git_head: absent
  logs/gate.log (215 bytes, sha256 6961ec19c8a086f30a5a0820ecbc8d55c5037ac4554fe11a8e56d4bb17e5a096)
  records/ci-3f9a1c07d2b4e6f8a0c1e3d5b7f9a2c4e6d8b0f1.json (105 bytes, sha256 e26d086265f54fe3e0596869dad81c7f843000e93d49d5d1bf67fc01c84f415d)
  records/pr-41.json (83 bytes, sha256 21574599976fe16cbe36121b3dea40f77898f1e7b7e9dd7645a88db8053c1d34)
```

Verify real `cargo-anneal` (`0.2.0-alpha.17`) Lean 4 Receipt Schema v3 snapshots offline (`examples/anneal/`):

```console
$ paperproof verify examples/anneal/report.md --bundle examples/anneal/bundle
line 5: OK receipt records crate_verified (status crate_verified)
line 6: OK receipt lists 4 assumption(s)
line 7: OK receipt records sandbox linux_bwrap
line 8: OK receipt source lib.rs sha256 matches
line 9: OK receipt records selected_unit_verified (status selected_unit_verified)
line 10: OK receipt records failed (status proof_failed)
line 11: OK receipt records selected_unit_verified (status tainted_selected_unit_verified)
line 12: OK receipt records crate_verified (status crate_verified)
claims checked: 8, not verified: 0, exit 0
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

And catch a whole-crate overclaim against a `selected_unit_verified` receipt (`exit 1`):

```console
$ paperproof verify examples/anneal/report-overclaim.md --bundle examples/anneal/bundle
line 5: CONTRADICTED overclaim: report claims crate/module verified against selected_unit_verified without naming selected unit(s): zero
claims checked: 1, not verified: 1, exit 1
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

## Zero-Server WASM Verdict Studio

Because `paperproof-core` is 100% pure Rust `std` with zero process spawning and zero I/O requirements (`BundleSource` / `MemoryBundle` / `MemoryRepo`), it compiles cleanly to `wasm32-unknown-unknown`.

Open **[david-engelmann.github.io/paperproof/playground/](https://david-engelmann.github.io/paperproof/playground/)** to edit reports, toggle `verify` vs `extract`, switch across 7 curated presets (`clean-release`, `count-quote-lie`, `record-log-forgery`, `missing-evidence`, `unmarked-prose`, `git-diff-violation`, `anneal-receipt`), and inspect live `in-toto` DSSE attestations locally in your browser.

## MCP Server & Agent Plugins

`paperproof mcp` runs an offline stdio MCP server exposing four read-only tools:

- `verify_report`
- `extract_report`
- `inspect_bundle`
- `attest_verdict`

Print ready-to-paste client configuration snippets:

```sh
paperproof mcp-config --client claude
paperproof mcp-config --client codex
paperproof mcp-config --client cursor
paperproof mcp-config --client generic
```

First-class plugin and skill manifests live directly in the repository: [`.claude-plugin/`](.claude-plugin/plugin.json), [`.codex-plugin/`](.codex-plugin/plugin.json), [`.cursor-plugin/`](.cursor-plugin/plugin.json), [`gemini-extension.json`](gemini-extension.json), [`glama.json`](glama.json), and [`skills/paperproof/SKILL.md`](skills/paperproof/SKILL.md).

## Release Benchmarks

Measured with `cargo run --release --locked --example bench -p paperproof-core` on Apple Silicon (full methodology in [docs/PERFORMANCE.md](docs/PERFORMANCE.md)):

| Workload | ns / op | Throughput (ops / sec) |
| --- | ---: | ---: |
| `verify_report_source` (4 file claims) | `4765` | `209867` |
| `verify_report_source` (8 mixed + git claims) | `19923` | `50193` |
| `attest::build_envelope` (8 claims) | `31232` | `32019` |
| `verify_extracted_source` (unmarked prose) | `54806` | `18246` |
| `sha256_hex` (4 KiB) | `70917` | `14101` |

## Documentation & Related Fleet Tools

- **[Operator Handbook (`mdBook`)](https://david-engelmann.github.io/paperproof/)** ([`book/`](book/src/README.md)): 12-chapter operational & security guide.
- **[Rust API Docs](https://david-engelmann.github.io/paperproof/api/paperproof_core/index.html)**: Published `rustdoc` reference for `paperproof-core` and `paperproof`.
- **[Design Decisions (`DECISIONS.md`)](DECISIONS.md)** · **[Brief](docs/BRIEF.md)** · **[Invariants](docs/INVARIANTS.md)** · **[Attestations (`D22`)](docs/ATTESTATION-EXPORT.md)** · **[Field Run Census](docs/FIELD-CENSUS-2026-11-28.md)**.
- **Sibling Fleet Verifiers & Tooling**: [`durer`](https://github.com/david-engelmann/durer) (`v1.0.0`, gated RL with Lean-checked thresholds and signed adapter receipts), [`badbatch`](https://github.com/david-engelmann/badbatch) (artifact recall walks), [`ironpost`](https://github.com/david-engelmann/ironpost), [`telorama`](https://github.com/david-engelmann/telorama), [`unheard`](https://github.com/david-engelmann/unheard), [`perishables`](https://github.com/david-engelmann/perishables), [`verirun`](https://github.com/david-engelmann/verirun).

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option. Root [LICENSE](LICENSE) distributes MIT terms for tool compatibility.
