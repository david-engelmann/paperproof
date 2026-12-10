//! Release-mode microbenchmarks for `paperproof-core`.
//!
//! Run with:
//! `cargo run --release -p paperproof-core --example bench`

use std::hint::black_box;
use std::time::Instant;

use paperproof_core::attest::{
    Statement, build_envelope, build_statement, status_counts, verify_stmt_claims,
};
use paperproof_core::extract::verify_extracted_source;
use paperproof_core::sha256::sha256_hex;
use paperproof_core::{MemoryBundle, MemoryRepo, Status, verify_report_source};

fn bench<F: FnMut()>(name: &str, iters: u32, mut f: F) {
    // Warmup
    for _ in 0..100 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    let ns_per_op = elapsed.as_secs_f64() * 1e9 / f64::from(iters);
    let ops_per_sec = f64::from(iters) / elapsed.as_secs_f64();
    println!("{name:<36} {ns_per_op:>10.0} ns/op  {ops_per_sec:>10.0} ops/s");
}

fn main() {
    let payload_4k = vec![b'a'; 4096];
    let notes = b"- step 1\n- step 2\n- changelog updated\n";
    let notes_sha = sha256_hex(notes);
    let log_bytes =
        b"running 12 tests\ntest result: ok. 12 passed; 0 failed; 0 skipped\nexit code 0\n";
    let pr_json = br#"{"number":41,"state":"closed","merged":true}"#;
    let ci_json = br#"{"head_sha":"0d1b555197dae32f1a1eda65898765d72513792f","status":"completed","conclusion":"success"}"#;

    let bundle = MemoryBundle::from_files([
        ("notes.txt", notes.as_slice()),
        ("logs/gate.log", log_bytes.as_slice()),
        ("records/pr-41.json", pr_json.as_slice()),
        (
            "records/ci-0d1b555197dae32f1a1eda65898765d72513792f.json",
            ci_json.as_slice(),
        ),
    ])
    .expect("valid benchmark bundle");

    let mut repo = MemoryRepo::new();
    repo.commits
        .insert("c4d71fb82be30000000000000000000000000000".to_string());
    repo.commits
        .insert("0d1b555197dae32f1a1eda65898765d72513792f".to_string());
    repo.parents.insert(
        "0d1b555197dae32f1a1eda65898765d72513792f".to_string(),
        vec!["c4d71fb82be30000000000000000000000000000".to_string()],
    );
    repo.diffs.insert(
        (
            "c4d71fb82be30000000000000000000000000000".to_string(),
            "0d1b555197dae32f1a1eda65898765d72513792f".to_string(),
        ),
        vec!["src/lib.rs".to_string(), "README.md".to_string()],
    );

    let file_report = format!(
        "- CLAIM: exists [evidence: exists notes.txt]\n\
         - CLAIM: quote [evidence: quote \"changelog updated\" in notes.txt]\n\
         - CLAIM: count [evidence: count \"^- \" in notes.txt == 3]\n\
         - CLAIM: hash [evidence: sha256 notes.txt == {notes_sha}]\n"
    );

    let full_report = format!(
        "{file_report}\
         - CLAIM: pr [evidence: pr 41 state == merged]\n\
         - CLAIM: ci [evidence: ci 0d1b555197dae32f1a1eda65898765d72513792f state == success]\n\
         - CLAIM: anc [evidence: ancestor c4d71fb of 0d1b555]\n\
         - CLAIM: diff [evidence: diff c4d71fb..0d1b555 touches src/lib.rs]\n"
    );

    let unmarked_report = format!(
        "PR #41 landed at commit 0d1b555197da with 12 passed and 0 failed.\n\
         Artifact digest {notes_sha} matched.\n"
    );

    let sample_verdict = verify_report_source(&full_report, &bundle, Some(&repo));
    assert_eq!(sample_verdict.exit_code(), 0);
    let statuses: Vec<Status> = sample_verdict.results.iter().map(|r| r.status).collect();
    let summary = status_counts(&statuses);
    let stmt_claims = verify_stmt_claims(&sample_verdict.results);
    let report_sha = sha256_hex(full_report.as_bytes());

    println!("paperproof-core benchmarks (release, in-memory BundleSource)");
    println!("---------------------------------------------------------------------");
    bench("sha256_hex (4 KiB)", 50_000, || {
        black_box(sha256_hex(black_box(&payload_4k)));
    });
    bench("verify_report (4 file claims)", 20_000, || {
        black_box(verify_report_source(
            black_box(&file_report),
            black_box(&bundle),
            None,
        ));
    });
    bench("verify_report (8 mixed+git claims)", 10_000, || {
        black_box(verify_report_source(
            black_box(&full_report),
            black_box(&bundle),
            Some(&repo),
        ));
    });
    bench("verify_extracted (unmarked prose)", 5_000, || {
        black_box(verify_extracted_source(
            black_box(&unmarked_report),
            black_box(&bundle),
            Some(&repo),
            None,
        ));
    });
    bench("attest::build_envelope (8 claims)", 20_000, || {
        let stmt = build_statement(&Statement {
            mode: "verify",
            report_name: "report.md",
            report_sha256: &report_sha,
            summary: &summary,
            claims: &stmt_claims,
            manifest_sha256: None,
            git_head: Some("0d1b555197dae32f1a1eda65898765d72513792f"),
            exit: 0,
        });
        black_box(build_envelope(&stmt));
    });
}
