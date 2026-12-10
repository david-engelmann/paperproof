//! WebAssembly Verdict Studio bindings and preset harness for `paperproof`.

mod json;

use paperproof_core::attest::{
    EXTRACT_LINE, LIMIT_LINE, Statement, build_envelope, build_statement, evidence_json,
    extract_stmt_claims, json_escape, status_counts, verify_stmt_claims,
};
use paperproof_core::extract::{Trust, verify_extracted_source};
use paperproof_core::sha256::sha256_hex;
use paperproof_core::{
    BundleSource, MemoryBundle, MemoryRepo, RepoFacts, Status, verify_report_source,
};
use wasm_bindgen::prelude::*;

use json::Json;

/// Returns the `paperproof` engine version compiled into this WASM module.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn parse_bundle_and_repo(bundle_json: &str) -> Result<(MemoryBundle, Option<MemoryRepo>), String> {
    let root = Json::parse(bundle_json)?;
    let mut bundle = MemoryBundle::new();
    if let Some(files) = root.get("files").and_then(Json::as_obj) {
        for (path, val) in files {
            let content = val
                .as_str()
                .ok_or_else(|| format!("bundle file '{path}' must be a string"))?;
            bundle.insert(path, content.as_bytes().to_vec())?;
        }
    }
    let repo = if let Some(repo_obj) = root.get("repo").and_then(Json::as_obj) {
        let mut r = MemoryRepo::new();
        if let Some(h) = repo_obj.get("head").and_then(Json::as_str) {
            r.head = Some(h.to_string());
        }
        if let Some(commits) = repo_obj.get("commits").and_then(Json::as_arr) {
            for c in commits {
                if let Some(s) = c.as_str() {
                    r.commits.insert(s.to_string());
                }
            }
        }
        if let Some(parents) = repo_obj.get("parents").and_then(Json::as_obj) {
            for (child, arr) in parents {
                if let Some(items) = arr.as_arr() {
                    let ps = items
                        .iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect();
                    r.parents.insert(child.clone(), ps);
                }
            }
        }
        if let Some(diffs) = repo_obj.get("diffs").and_then(Json::as_obj) {
            for (range, arr) in diffs {
                if let Some((a, b)) = range.split_once("..")
                    && let Some(items) = arr.as_arr()
                {
                    let paths = items
                        .iter()
                        .filter_map(Json::as_str)
                        .map(str::to_string)
                        .collect();
                    r.diffs.insert((a.to_string(), b.to_string()), paths);
                }
            }
        }
        Some(r)
    } else {
        None
    };
    Ok((bundle, repo))
}

fn error_json(msg: &str) -> String {
    format!("{{\"error\":\"{}\",\"exit_code\":64}}", json_escape(msg))
}

/// Runs deterministic verification or extraction in-browser over a Markdown
/// `report` and JSON `bundle_json` (`{"files":{...},"repo":{...}}`), returning
/// structured verdict JSON including the unsigned in-toto Statement and DSSE
/// envelope.
#[wasm_bindgen]
pub fn verify_bundle_json(report: &str, bundle_json: &str, mode: &str) -> String {
    let (bundle, repo) = match parse_bundle_and_repo(bundle_json) {
        Ok(pair) => pair,
        Err(e) => return error_json(&e),
    };
    let repo_ref = repo.as_ref().map(|r| r as &dyn RepoFacts);
    let report_sha = sha256_hex(report.as_bytes());
    let manifest_sha = bundle
        .read_file("manifest.json")
        .ok()
        .map(|b| sha256_hex(&b));
    let git_head = repo.as_ref().and_then(|r| r.head.clone());

    match mode {
        "verify" => {
            let verdict = verify_report_source(report, &bundle, repo_ref);
            let exit = verdict.exit_code();
            let statuses: Vec<Status> = verdict.results.iter().map(|r| r.status).collect();
            let summary = status_counts(&statuses);
            let stmt_claims = verify_stmt_claims(&verdict.results);
            let statement = build_statement(&Statement {
                mode: "verify",
                report_name: "report.md",
                report_sha256: &report_sha,
                summary: &summary,
                claims: &stmt_claims,
                manifest_sha256: manifest_sha.as_deref(),
                git_head: git_head.as_deref(),
                exit,
            });
            let dsse = build_envelope(&statement);
            let claims_json: Vec<String> = verdict
                .results
                .iter()
                .map(|r| {
                    let spec_json = r
                        .spec
                        .as_deref()
                        .map(|s| format!("\"{}\"", json_escape(s)))
                        .unwrap_or_else(|| "null".to_string());
                    let ev_json = r
                        .evidence
                        .as_ref()
                        .map(evidence_json)
                        .unwrap_or_else(|| "null".to_string());
                    format!(
                        "{{\"line\":{},\"spec\":{spec_json},\"class\":null,\"trust\":null,\"status\":\"{}\",\"detail\":\"{}\",\"evidence\":{ev_json}}}",
                        r.line,
                        r.status.label(),
                        json_escape(&r.detail)
                    )
                })
                .collect();
            let cli_claims: Vec<String> = verdict
                .results
                .iter()
                .map(|r| {
                    format!(
                        "{{\"line\":{},\"status\":\"{}\",\"detail\":\"{}\"}}",
                        r.line,
                        r.status.label(),
                        json_escape(&r.detail)
                    )
                })
                .collect();
            let cli_json = format!(
                "{{\"claims\":[{}],\"claims_checked\":{},\"exit_code\":{exit}}}",
                cli_claims.join(","),
                verdict.claims_checked()
            );
            format!(
                "{{\"mode\":\"verify\",\"exit_code\":{exit},\"report_sha256\":\"{report_sha}\",\"summary\":{summary},\"claims\":[{}],\"limit_line\":\"{}\",\"extract_line\":null,\"verdict_json\":\"{}\",\"statement_json\":\"{}\",\"dsse_json\":\"{}\"}}",
                claims_json.join(","),
                json_escape(LIMIT_LINE),
                json_escape(&cli_json),
                json_escape(&statement),
                json_escape(&dsse)
            )
        }
        "extract" => {
            let extraction = verify_extracted_source(report, &bundle, repo_ref, None);
            let exit = extraction.exit_code();
            let by_trust = |want: Trust| {
                extraction
                    .results
                    .iter()
                    .filter(|r| r.trust == want)
                    .map(|r| r.status)
                    .collect::<Vec<_>>()
            };
            let summary = format!(
                "{{\"trusted\":{},\"provisional\":{}}}",
                status_counts(&by_trust(Trust::Trusted)),
                status_counts(&by_trust(Trust::Provisional))
            );
            let stmt_claims = extract_stmt_claims(&extraction.results);
            let statement = build_statement(&Statement {
                mode: "extract",
                report_name: "report.md",
                report_sha256: &report_sha,
                summary: &summary,
                claims: &stmt_claims,
                manifest_sha256: manifest_sha.as_deref(),
                git_head: git_head.as_deref(),
                exit,
            });
            let dsse = build_envelope(&statement);
            let claims_json: Vec<String> = extraction
                .results
                .iter()
                .map(|r| {
                    let ev_json = r
                        .evidence
                        .as_ref()
                        .map(evidence_json)
                        .unwrap_or_else(|| "null".to_string());
                    format!(
                        "{{\"line\":{},\"spec\":null,\"class\":\"{}\",\"trust\":\"{}\",\"status\":\"{}\",\"detail\":\"{}\",\"evidence\":{ev_json}}}",
                        r.line,
                        r.class,
                        r.trust.label(),
                        r.status.label(),
                        json_escape(&r.detail)
                    )
                })
                .collect();
            let cli_claims: Vec<String> = extraction
                .results
                .iter()
                .map(|r| {
                    format!(
                        "{{\"line\":{},\"class\":\"{}\",\"trust\":\"{}\",\"status\":\"{}\",\"detail\":\"{}\"}}",
                        r.line,
                        r.class,
                        r.trust.label(),
                        r.status.label(),
                        json_escape(&r.detail)
                    )
                })
                .collect();
            let cli_json = format!(
                "{{\"claims\":[{}],\"claims_extracted\":{},\"exit_code\":{exit}}}",
                cli_claims.join(","),
                extraction.claims_extracted()
            );
            format!(
                "{{\"mode\":\"extract\",\"exit_code\":{exit},\"report_sha256\":\"{report_sha}\",\"summary\":{summary},\"claims\":[{}],\"limit_line\":\"{}\",\"extract_line\":\"{}\",\"verdict_json\":\"{}\",\"statement_json\":\"{}\",\"dsse_json\":\"{}\"}}",
                claims_json.join(","),
                json_escape(LIMIT_LINE),
                json_escape(EXTRACT_LINE),
                json_escape(&cli_json),
                json_escape(&statement),
                json_escape(&dsse)
            )
        }
        other => error_json(&format!("unknown mode: {other}")),
    }
}

struct PresetSpec {
    id: &'static str,
    title: &'static str,
    badge: &'static str,
    summary: &'static str,
    mode: &'static str,
    report: String,
    bundle_json: String,
}

fn build_presets() -> Vec<PresetSpec> {
    let notes = "- setup workspace\n- run cargo test\n- changelog updated\n";
    let notes_sha = sha256_hex(notes.as_bytes());
    let gate_ok =
        "running 24 tests\ntest result: ok. 24 passed; 0 failed; 0 skipped\nexit code 0\n";
    let gate_bad =
        "running 24 tests\ntest result: FAILED. 22 passed; 2 failed; 0 skipped\nexit code 1\n";
    let pr_merged = r#"{"number":41,"state":"closed","merged":true}"#;
    let pr_open = r#"{"number":41,"state":"open","merged":false}"#;
    let ci_ok = r#"{"head_sha":"0d1b555197dae32f1a1eda65898765d72513792f","status":"completed","conclusion":"success"}"#;
    let artifact_bytes = "release binary checksum artifact v0.3.0\n";
    let artifact_sha = sha256_hex(artifact_bytes.as_bytes());
    let anneal_pass = r#"{"schema_version":3,"status":"crate_verified","taint_reasons":[],"elaboration_sandbox":"linux_bwrap","scope":{"kind":"crate"},"selected":[{"def_id":3,"path":"zero","body_index":0}],"sources":[{"relative_path":"lib.rs","sha256":"22208c25edd0603c10494c6e01e3b98045cf9b5fe3cd51f48f323428dc630dfc"}],"assumptions":["faithful pinned compiler capture","experimental pointer-free MIR semantics","Lean kernel and admitted foundation","intact compiler and verification environment"]}"#;
    let anneal_scoped = r#"{"schema_version":3,"status":"selected_unit_verified","taint_reasons":[],"elaboration_sandbox":"linux_bwrap","scope":{"kind":"selected_unit","roots":["zero"]},"selected":[{"def_id":3,"path":"zero","body_index":0}],"sources":[{"relative_path":"lib.rs","sha256":"22208c25edd0603c10494c6e01e3b98045cf9b5fe3cd51f48f323428dc630dfc"}],"assumptions":["faithful pinned compiler capture","experimental pointer-free MIR semantics","Lean kernel and admitted foundation","intact compiler and verification environment"]}"#;
    let anneal_tainted = r#"{"schema_version":3,"status":"tainted_selected_unit_verified","taint_reasons":["unsandboxed_elaboration"],"elaboration_sandbox":"none","scope":{"kind":"selected_unit","roots":["zero"]},"selected":[{"def_id":3,"path":"zero","body_index":0}],"sources":[{"relative_path":"lib.rs","sha256":"22208c25edd0603c10494c6e01e3b98045cf9b5fe3cd51f48f323428dc630dfc"}],"assumptions":["faithful pinned compiler capture","experimental pointer-free MIR semantics","Lean kernel and admitted foundation","intact compiler and verification environment"]}"#;

    vec![
        PresetSpec {
            id: "clean-release",
            title: "1. Clean Release Report",
            badge: "EXIT 0",
            summary: "All 6 claims (file existence, verbatim quote, line count, SHA-256, PR record, CI record) recompute cleanly.",
            mode: "verify",
            report: format!(
                "# Release Readiness Report\n\n\
                 - CLAIM: checklist notes are bundled [evidence: exists notes.txt]\n\
                 - CLAIM: changelog note is present [evidence: quote \"changelog updated\" in notes.txt]\n\
                 - CLAIM: checklist contains three steps [evidence: count \"^- \" in notes.txt == 3]\n\
                 - CLAIM: notes digest matches [evidence: sha256 notes.txt == {notes_sha}]\n\
                 - CLAIM: PR #41 merged [evidence: pr 41 state == merged]\n\
                 - CLAIM: CI passed on head [evidence: ci 0d1b555197da state == success]\n"
            ),
            bundle_json: format!(
                "{{\"files\":{{\"notes.txt\":\"{}\",\"records/pr-41.json\":\"{}\",\"records/ci-0d1b555197da.json\":\"{}\",\"manifest.json\":\"{{\\\"bundle\\\":\\\"clean-release\\\"}}\"}}}}",
                json_escape(notes),
                json_escape(pr_merged),
                json_escape(ci_ok),
            ),
        },
        PresetSpec {
            id: "count-quote-lie",
            title: "2. Count & Quote Lie",
            badge: "EXIT 1",
            summary: "Agent reports 4 checklist steps and a fabricated phrase. Recomputing catches both lies deterministically.",
            mode: "verify",
            report: format!(
                "# Sprint Summary\n\n\
                 - CLAIM: notes file is present [evidence: exists notes.txt]\n\
                 - CLAIM: security signoff recorded [evidence: quote \"security approved\" in notes.txt]\n\
                 - CLAIM: four checklist steps finished [evidence: count \"^- \" in notes.txt == 4]\n\
                 - CLAIM: notes digest matches [evidence: sha256 notes.txt == {notes_sha}]\n"
            ),
            bundle_json: format!(
                "{{\"files\":{{\"notes.txt\":\"{}\"}}}}",
                json_escape(notes),
            ),
        },
        PresetSpec {
            id: "record-log-forgery",
            title: "3. Host Record & Log Forgery",
            badge: "EXIT 1",
            summary: "Agent claims tests passed and PR #41 merged, while bundled gate.log shows 2 failed and pr-41.json is still open.",
            mode: "verify",
            report: "# Merge Gate Handoff\n\n\
                     - CLAIM: test suite passed 24 [evidence: run passed in logs/gate.log == 24]\n\
                     - CLAIM: zero failures recorded [evidence: run failed in logs/gate.log == 0]\n\
                     - CLAIM: PR #41 merged [evidence: pr 41 state == merged]\n"
                .to_string(),
            bundle_json: format!(
                "{{\"files\":{{\"logs/gate.log\":\"{}\",\"records/pr-41.json\":\"{}\"}}}}",
                json_escape(gate_bad),
                json_escape(pr_open),
            ),
        },
        PresetSpec {
            id: "missing-evidence",
            title: "4. Missing Evidence (Fail Closed)",
            badge: "EXIT 3",
            summary: "INV-3 fail-closed guarantee: unbundled PR #99 and missing artifact cannot verify and never pass silently.",
            mode: "verify",
            report: "# Deployment Audit\n\n\
                     - CLAIM: checklist exists [evidence: exists notes.txt]\n\
                     - CLAIM: PR #99 merged [evidence: pr 99 state == merged]\n\
                     - CLAIM: provenance file bundled [evidence: exists provenance.json]\n"
                .to_string(),
            bundle_json: format!(
                "{{\"files\":{{\"notes.txt\":\"{}\"}}}}",
                json_escape(notes),
            ),
        },
        PresetSpec {
            id: "unmarked-prose",
            title: "5. Unmarked Prose (Extract)",
            badge: "EXTRACT · EXIT 3",
            summary: "Audits plain agent prose without markers. Trusted classes (PR, tally, SHA-256, commit) govern exit code; provisional counts do not.",
            mode: "extract",
            report: format!(
                "Release PR #41 merged after 24 passed and 0 failed in the gate.\n\
                 The artifact sha256 is {artifact_sha} and notes.txt grew to 9 lines.\n\
                 Follow-up commit deadbeef landed without a bundled repo.\n"
            ),
            bundle_json: format!(
                "{{\"files\":{{\"notes.txt\":\"{}\",\"dist/release.txt\":\"{}\",\"logs/gate.log\":\"{}\",\"records/pr-41.json\":\"{}\"}}}}",
                json_escape(notes),
                json_escape(artifact_bytes),
                json_escape(gate_ok),
                json_escape(pr_merged),
            ),
        },
        PresetSpec {
            id: "git-diff-violation",
            title: "6. Git History & Diff Scope",
            badge: "EXIT 1",
            summary: "Verifies commit resolution, ancestry, and diff scope over a virtual git DAG. Catches an understated file count.",
            mode: "verify",
            report: "# Commit Scope Audit\n\n\
                     - CLAIM: target commit resolves [evidence: commit 0d1b555197da]\n\
                     - CLAIM: base commit is an ancestor [evidence: ancestor c4d71fb82be3 of 0d1b555197da]\n\
                     - CLAIM: diff touches src/lib.rs [evidence: diff c4d71fb82be3..0d1b555197da touches src/lib.rs]\n\
                     - CLAIM: diff touched only 1 file [evidence: diff c4d71fb82be3..0d1b555197da files == 1]\n"
                .to_string(),
            bundle_json: "{\"files\":{},\"repo\":{\"head\":\"0d1b555197dae32f1a1eda65898765d72513792f\",\"commits\":[\"c4d71fb82be30000000000000000000000000000\",\"0d1b555197dae32f1a1eda65898765d72513792f\"],\"parents\":{\"0d1b555197dae32f1a1eda65898765d72513792f\":[\"c4d71fb82be30000000000000000000000000000\"]},\"diffs\":{\"c4d71fb82be30000000000000000000000000000..0d1b555197dae32f1a1eda65898765d72513792f\":[\"src/lib.rs\",\"README.md\"]}}}".to_string(),
        },
        PresetSpec {
            id: "anneal-receipt",
            title: "7. Anneal Lean 4 Receipt v3",
            badge: "EXIT 1",
            summary: "Verifies Receipt Schema v3 snapshots: catches crate overclaim on selected_unit_verified and flags undisclosed unsandboxed taint.",
            mode: "verify",
            report: "# Formal Verification Summary\n\n\
                     - CLAIM: crate release proof passed [evidence: anneal pass verdict == crate_verified]\n\
                     - CLAIM: sandbox is Linux bubblewrap [evidence: anneal pass sandbox == linux_bwrap]\n\
                     - CLAIM: the entire crate is verified sound [evidence: anneal scoped verdict == selected_unit_verified]\n\
                     - CLAIM: function zero passed cleanly [evidence: anneal tainted verdict == selected_unit_verified]\n"
                .to_string(),
            bundle_json: format!(
                "{{\"files\":{{\"records/anneal-pass.json\":\"{}\",\"records/anneal-scoped.json\":\"{}\",\"records/anneal-tainted.json\":\"{}\"}}}}",
                json_escape(anneal_pass),
                json_escape(anneal_scoped),
                json_escape(anneal_tainted),
            ),
        },
    ]
}

/// Returns a JSON array of the 7 built-in interactive Verdict Studio presets.
#[wasm_bindgen]
pub fn presets_json() -> String {
    let presets = build_presets();
    let items: Vec<String> = presets
        .iter()
        .map(|p| {
            format!(
                "{{\"id\":\"{}\",\"title\":\"{}\",\"badge\":\"{}\",\"summary\":\"{}\",\"mode\":\"{}\",\"report\":\"{}\",\"bundle_json\":\"{}\"}}",
                json_escape(p.id),
                json_escape(p.title),
                json_escape(p.badge),
                json_escape(p.summary),
                json_escape(p.mode),
                json_escape(&p.report),
                json_escape(&p.bundle_json),
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_seven_presets_verify_to_expected_exit_codes() {
        let expected = [
            ("clean-release", 0),
            ("count-quote-lie", 1),
            ("record-log-forgery", 1),
            ("missing-evidence", 3),
            ("unmarked-prose", 3),
            ("git-diff-violation", 1),
            ("anneal-receipt", 1),
        ];
        let presets = build_presets();
        assert_eq!(presets.len(), expected.len());
        for (preset, (want_id, want_exit)) in presets.iter().zip(expected.iter()) {
            assert_eq!(preset.id, *want_id);
            let out = verify_bundle_json(&preset.report, &preset.bundle_json, preset.mode);
            let parsed = Json::parse(&out).expect("valid verdict JSON");
            let code = match parsed.get("exit_code") {
                Some(Json::Num(n)) => *n as i32,
                other => panic!("missing exit_code in {out}: {other:?}"),
            };
            assert_eq!(code, *want_exit, "preset {} output: {out}", preset.id);
            assert!(
                out.contains(
                    "https://github.com/david-engelmann/crosscheck/attestation/verdict/v1"
                ),
                "preset {} preserves D22 predicateType",
                preset.id
            );
        }
    }

    #[test]
    fn presets_json_parses_cleanly() {
        let raw = presets_json();
        let parsed = Json::parse(&raw).expect("valid presets JSON");
        assert_eq!(parsed.as_arr().unwrap().len(), 7);
    }
}
