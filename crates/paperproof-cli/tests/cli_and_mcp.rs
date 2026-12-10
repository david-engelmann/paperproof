//! Integration tests for the `paperproof` CLI and read-only stdio MCP server.

use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_paperproof")
}

#[test]
fn version_and_help_exit_zero() {
    let ver = Command::new(bin()).arg("--version").output().unwrap();
    assert_eq!(ver.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&ver.stdout).trim(),
        "paperproof 0.3.0"
    );

    let help = Command::new(bin()).arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("paperproof verify"));
    assert!(help_text.contains("paperproof mcp"));
}

#[test]
fn quickstart_and_mixed_exit_codes_and_formats() {
    let ok = Command::new(bin())
        .args([
            "verify",
            "../../examples/quickstart/report.md",
            "--bundle",
            "../../examples/quickstart/bundle",
        ])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    let ok_out = String::from_utf8_lossy(&ok.stdout);
    assert!(ok_out.contains("claims checked: 4, not verified: 0, exit 0"));
    assert!(ok_out.contains("Note: paperproof proves"));

    let wrong = Command::new(bin())
        .args([
            "verify",
            "../../examples/quickstart/report-wrong.md",
            "--bundle",
            "../../examples/quickstart/bundle",
            "--format",
            "sarif",
        ])
        .output()
        .unwrap();
    assert_eq!(wrong.status.code(), Some(1));
    let sarif = String::from_utf8_lossy(&wrong.stdout);
    assert!(sarif.contains("\"version\":\"2.1.0\""));
    assert!(sarif.contains("\"ruleId\":\"PP001\""));

    let md = Command::new(bin())
        .args([
            "verify",
            "../../examples/mixed/report.md",
            "--bundle",
            "../../examples/mixed/bundle",
            "--format",
            "markdown",
        ])
        .output()
        .unwrap();
    assert_eq!(md.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&md.stdout).contains("| Line | Status | Detail |"));

    let gh = Command::new(bin())
        .args([
            "verify",
            "../../examples/mixed/report.md",
            "--bundle",
            "../../examples/mixed/bundle",
            "--format",
            "github",
        ])
        .output()
        .unwrap();
    assert_eq!(gh.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&gh.stdout).contains("::error file="));
}

#[test]
fn attest_and_dsse_are_deterministic_and_keep_d22_predicate() {
    let a = Command::new(bin())
        .args([
            "verify",
            "../../examples/quickstart/report.md",
            "--bundle",
            "../../examples/quickstart/bundle",
            "--attest-dsse",
        ])
        .output()
        .unwrap();
    let b = Command::new(bin())
        .args([
            "verify",
            "../../examples/quickstart/report.md",
            "--bundle",
            "../../examples/quickstart/bundle",
            "--attest-dsse",
        ])
        .output()
        .unwrap();
    assert_eq!(a.status.code(), Some(0));
    assert_eq!(a.stdout, b.stdout);

    let stmt = Command::new(bin())
        .args([
            "verify",
            "../../examples/quickstart/report.md",
            "--bundle",
            "../../examples/quickstart/bundle",
            "--attest",
        ])
        .output()
        .unwrap();
    let stmt_str = String::from_utf8_lossy(&stmt.stdout);
    assert!(stmt_str.contains(
        "\"predicateType\":\"https://github.com/david-engelmann/crosscheck/attestation/verdict/v1\""
    ));
    assert!(stmt_str.contains("\"name\":\"paperproof\""));
}

#[test]
fn inspect_doctor_completions_and_mcp_config() {
    let insp = Command::new(bin())
        .args([
            "inspect",
            "--bundle",
            "../../examples/records/bundle",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(insp.status.code(), Some(0));
    let insp_str = String::from_utf8_lossy(&insp.stdout);
    assert!(insp_str.contains("\"file_count\":3"));
    assert!(insp_str.contains("records/pr-41.json"));

    let doc = Command::new(bin())
        .args([
            "doctor",
            "--bundle",
            "../../examples/records/bundle",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(doc.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&doc.stdout).contains("\"healthy\":true"));

    for sh in ["bash", "zsh", "fish", "powershell"] {
        let comp = Command::new(bin())
            .args(["completions", sh])
            .output()
            .unwrap();
        assert_eq!(comp.status.code(), Some(0), "completions {sh}");
        assert!(!comp.stdout.is_empty());
    }

    let cfg = Command::new(bin())
        .args(["mcp-config", "--client", "claude"])
        .output()
        .unwrap();
    assert_eq!(cfg.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&cfg.stdout).contains("\"paperproof\""));
}

#[test]
fn mcp_stdio_initialize_list_and_call() {
    let mut child = Command::new(bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"verify_report","arguments":{{"report":"- CLAIM: ok [evidence: count \"^- \" in notes.txt == 2]\n","files":{{"notes.txt":"- a\n- b\n"}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"attest_verdict","arguments":{{"report":"- CLAIM: ok [evidence: exists notes.txt]\n","format":"dsse","files":{{"notes.txt":"hi"}}}}}}}}"#
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let lines: Vec<&str> = std::str::from_utf8(&out.stdout).unwrap().lines().collect();
    assert_eq!(lines.len(), 4, "got: {lines:?}");
    assert!(lines[0].contains("\"protocolVersion\":\"2024-11-05\""));
    assert!(lines[1].contains("\"readOnlyHint\":true"));
    assert!(lines[1].contains("verify_report"));
    assert!(lines[1].contains("extract_report"));
    assert!(lines[1].contains("inspect_bundle"));
    assert!(lines[1].contains("attest_verdict"));
    assert!(lines[2].contains("\\\"exit_code\\\":0"));
    assert!(lines[3].contains("application/vnd.in-toto+json"));
}

#[test]
fn invalid_usage_and_missing_inputs_return_d5_codes() {
    let bad_flag = Command::new(bin())
        .args(["verify", "--bogus"])
        .output()
        .unwrap();
    assert_eq!(bad_flag.status.code(), Some(64));

    let missing = Command::new(bin())
        .args([
            "verify",
            "no-such-report.md",
            "--bundle",
            "../../examples/quickstart/bundle",
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(66));
}

#[test]
fn anneal_examples_verify_overclaim_taint_sarif_dsse_and_inspect() {
    let clean = Command::new(bin())
        .args([
            "verify",
            "../../examples/anneal/report.md",
            "--bundle",
            "../../examples/anneal/bundle",
        ])
        .output()
        .unwrap();
    assert_eq!(clean.status.code(), Some(0));
    let clean_out = String::from_utf8_lossy(&clean.stdout);
    assert!(clean_out.contains("claims checked: 8, not verified: 0, exit 0"));

    let overclaim = Command::new(bin())
        .args([
            "verify",
            "../../examples/anneal/report-overclaim.md",
            "--bundle",
            "../../examples/anneal/bundle",
            "--format",
            "sarif",
        ])
        .output()
        .unwrap();
    assert_eq!(overclaim.status.code(), Some(1));
    let overclaim_out = String::from_utf8_lossy(&overclaim.stdout);
    assert!(overclaim_out.contains("\"ruleId\":\"PP001\""));
    assert!(overclaim_out.contains("overclaim"));

    let tainted = Command::new(bin())
        .args([
            "verify",
            "../../examples/anneal/report-tainted.md",
            "--bundle",
            "../../examples/anneal/bundle",
        ])
        .output()
        .unwrap();
    assert_eq!(tainted.status.code(), Some(3));
    let tainted_out = String::from_utf8_lossy(&tainted.stdout);
    assert!(tainted_out.contains("UNVERIFIABLE"));

    let dsse = Command::new(bin())
        .args([
            "verify",
            "../../examples/anneal/report.md",
            "--bundle",
            "../../examples/anneal/bundle",
            "--attest-dsse",
        ])
        .output()
        .unwrap();
    assert_eq!(dsse.status.code(), Some(0));
    let dsse_out = String::from_utf8_lossy(&dsse.stdout);
    assert!(dsse_out.contains("application/vnd.in-toto+json"));

    let inspect = Command::new(bin())
        .args([
            "inspect",
            "--bundle",
            "../../examples/anneal/bundle",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(inspect.status.code(), Some(0));
    let inspect_out = String::from_utf8_lossy(&inspect.stdout);
    assert!(inspect_out.contains("records/anneal-pass.json"));
    assert!(inspect_out.contains("records/anneal-tainted.json"));
}
