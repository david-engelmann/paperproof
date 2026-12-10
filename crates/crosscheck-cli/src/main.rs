//! The crosscheck command line.
//!
//! Usage: crosscheck verify REPORT --bundle DIR [--json] [--attest] [--attest-dsse]
//!        crosscheck extract REPORT --bundle DIR [--json] [--attest] [--attest-dsse]
//!
//! The extract mode audits a report that carries no evidence
//! markers, under the bundle-answers rule of DECISIONS.md D16.
//!
//! With --attest, the run prints the verdict as an in-toto
//! Statement instead of the usual rendering (DECISIONS.md
//! D19): the same verdict, in attestation shape, unsigned,
//! deterministic. The exit code is the verdict's either way.
//! --attest takes precedence over --json when both are given.
//!
//! With --attest-dsse, the run prints that same Statement
//! wrapped in a DSSE envelope (DECISIONS.md D22): the payload
//! is the exact Statement bytes, base64-encoded, and the
//! signatures array is empty. Signing stays the caller's step,
//! with the caller's tooling. --attest-dsse takes precedence
//! over --attest when both are given.
//!
//! Exit codes are the verdict contract in DECISIONS.md D5: 0 verified,
//! 1 contradicted, 2 malformed, 3 unverifiable, 64 usage, 66 input
//! unreadable.
//!
//! A first run, from the repository root after `cargo build`:
//!
//! ```text
//! $ ./target/debug/crosscheck verify examples/quickstart/report.md --bundle examples/quickstart/bundle
//! line 5: OK exists
//! line 6: OK span found verbatim
//! line 7: OK count 3
//! line 8: OK sha256 matches
//! claims checked: 4, not verified: 0, exit 0
//! ```
//!
//! The examples directory in the repository holds one runnable
//! example per claim kind, each with its captured output.
//!
//! Git claims are checked when the bundle carries a repository in
//! its `repo` directory. The adapter below is the product's only
//! process surface: it invokes the auditor's git with a fixed
//! subcommand set and argument vectors, never a shell, and the only
//! report-derived values it passes are commit identifiers the core
//! has already validated as hex (INV-1, INV-8).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crosscheck_core::extract::{ExtractedResult, Trust, verify_extracted};
use crosscheck_core::sha256::sha256_hex;
use crosscheck_core::{
    ClaimResult, EvidenceValue, RecordEvidence, RepoFacts, Status, Tri, verify_report_repo,
};

/// RepoFacts supplied by the auditor's git, run against the
/// repository bundled at `dir`.
struct GitRepo {
    /// Path of the bundled repository, either a git directory or a checkout
    /// with a `.git` subdirectory.
    dir: PathBuf,
}

impl GitRepo {
    /// The repository's HEAD commit, for the attestation's
    /// bundle pin; None when it cannot be read.
    fn head(&self) -> Option<String> {
        let (code, out) = self.run(&["rev-parse", "HEAD"])?;
        if code == 0 {
            Some(out.trim().to_string())
        } else {
            None
        }
    }

    /// Run git with the given arguments. Returns the exit code and
    /// stdout, or None when git could not be run at all.
    fn run(&self, args: &[&str]) -> Option<(i32, String)> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .output()
            .ok()?;
        Some((
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        ))
    }
}

impl RepoFacts for GitRepo {
    /// Asks `git rev-parse --verify --quiet SHA^{commit}` in the bundled
    /// repository.
    fn resolves_to_commit(&self, sha: &str) -> Tri {
        let spec = format!("{sha}^{{commit}}");
        match self.run(&["rev-parse", "--verify", "--quiet", &spec]) {
            Some((0, _)) => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Unknown,
        }
    }

    /// Asks `git merge-base --is-ancestor` after both sides resolve as commits.
    fn is_ancestor(&self, anc: &str, desc: &str) -> Tri {
        if self.resolves_to_commit(anc) != Tri::Yes || self.resolves_to_commit(desc) != Tri::Yes {
            return Tri::Unknown;
        }
        match self.run(&["merge-base", "--is-ancestor", anc, desc]) {
            Some((0, _)) => Tri::Yes,
            Some((1, _)) => Tri::No,
            _ => Tri::Unknown,
        }
    }

    /// Asks `git diff --name-only A B` and returns the paths, or None if git
    /// fails.
    fn diff_files(&self, a: &str, b: &str) -> Option<Vec<String>> {
        let (code, out) = self.run(&["diff", "--name-only", a, b])?;
        if code != 0 {
            return None;
        }
        Some(
            out.lines()
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect(),
        )
    }
}

/// The limit line printed after a text verdict. It is also the `limit`
/// field inside an exported Statement.
const LIMIT_LINE: &str = "Note: crosscheck proves that cited spans exist, hashes match, counts \
recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.";

/// The extra note printed after an extract-mode text verdict.
const EXTRACT_LINE: &str = "Note: extraction checks the claim classes the measurements support, \
each at its measured standing. The marker convention remains the complete path, and a claim \
the bundle cannot answer is unverifiable, not false.";

/// Prints the two usage lines to stderr and returns exit code 64.
fn usage() -> ExitCode {
    eprintln!("usage: crosscheck verify REPORT --bundle DIR [--json] [--attest] [--attest-dsse]");
    eprintln!("       crosscheck extract REPORT --bundle DIR [--json] [--attest] [--attest-dsse]");
    ExitCode::from(64)
}

/// Escapes a string for inclusion in a JSON string value.
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// One verdict row for output. The extract mode's rows carry
/// a class and a trust standing; the verify mode's do not.
struct Row<'a> {
    /// One-based line number of the claim in the report.
    line: usize,
    /// The extract-mode class, such as `pr` or `tally`. None in verify mode.
    class: Option<&'a str>,
    /// The extract-mode trust standing. None in verify mode.
    trust: Option<&'a str>,
    /// How the claim came out.
    status: Status,
    /// The short reason the command line prints.
    detail: &'a str,
}

/// Prints the verdict as one JSON object. `count_key` is `claims_checked`
/// in verify mode and `claims_extracted` in extract mode.
fn print_json(rows: &[Row], count_key: &str, count: usize, exit: i32) {
    let mut out = String::from("{\"claims\":[");
    for (n, r) in rows.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        out.push_str(&format!("{{\"line\":{}", r.line));
        if let Some(class) = r.class {
            out.push_str(&format!(",\"class\":\"{}\"", class));
        }
        if let Some(trust) = r.trust {
            out.push_str(&format!(",\"trust\":\"{}\"", trust));
        }
        out.push_str(&format!(
            ",\"status\":\"{}\",\"detail\":\"{}\"}}",
            r.status.label(),
            json_escape(r.detail)
        ));
    }
    out.push_str(&format!("],\"{count_key}\":{count},\"exit_code\":{exit}}}"));
    println!("{out}");
}

/// Prints one text line per claim.
fn print_text(rows: &[Row]) {
    for r in rows {
        match (r.class, r.trust) {
            (Some(class), Some(trust)) => println!(
                "line {}: {} {} {} {}",
                r.line,
                class,
                trust,
                r.status.label(),
                r.detail
            ),
            _ => println!("line {}: {} {}", r.line, r.status.label(), r.detail),
        }
    }
}

/// The in-toto `predicateType` URL carried in every Statement.
const PREDICATE_TYPE: &str = "https://github.com/david-engelmann/crosscheck/attestation/verdict/v1";

/// One claim as the attestation carries it: the union of the
/// two modes' per-claim fields, each present only where the
/// mode has it.
struct StmtClaim<'a> {
    /// One-based line number of the claim in the report.
    line: usize,
    /// The marker spec as written, in verify mode only.
    spec: Option<&'a str>,
    /// The extract-mode class. None in verify mode.
    class: Option<&'a str>,
    /// The extract-mode trust standing. None in verify mode.
    trust: Option<&'a str>,
    /// How the claim came out.
    status: Status,
    /// The short reason, as the text verdict prints it.
    detail: &'a str,
    /// The bundled record the verdict rested on, when one was read.
    evidence: Option<&'a RecordEvidence>,
}

/// Renders one `RecordEvidence` value as a JSON object.
fn evidence_json(ev: &RecordEvidence) -> String {
    let mut out = format!(
        "{{\"path\":\"{}\",\"sha256\":\"{}\",\"fields\":{{",
        json_escape(&ev.path),
        json_escape(&ev.sha256)
    );
    for (n, (key, value)) in ev.fields.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        out.push_str(&format!("\"{}\":", json_escape(key)));
        match value {
            EvidenceValue::Text(s) => out.push_str(&format!("\"{}\"", json_escape(s))),
            EvidenceValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            EvidenceValue::Number(s) => out.push_str(s),
        }
    }
    out.push_str("}}");
    out
}

/// Renders the four-way status counts as a JSON object for the Statement
/// summary.
fn status_counts(statuses: &[Status]) -> String {
    let count = |want: Status| statuses.iter().filter(|s| **s == want).count();
    format!(
        "{{\"verified\":{},\"contradicted\":{},\"unverifiable\":{},\"malformed\":{}}}",
        count(Status::Ok),
        count(Status::Contradicted),
        count(Status::Unverifiable),
        count(Status::Malformed)
    )
}

/// Everything a Statement renders, gathered by the caller.
struct Statement<'a> {
    mode: &'a str,
    report_name: &'a str,
    report_sha256: &'a str,
    summary: &'a str,
    claims: &'a [StmtClaim<'a>],
    manifest_sha256: Option<&'a str>,
    git_head: Option<&'a str>,
    exit: i32,
}

/// Render a verdict as an in-toto Statement (D19). Pure and
/// deterministic: the same inputs render byte-identically,
/// and the predicate carries no wall-clock time.
fn build_statement(stmt: &Statement) -> String {
    let mut out = String::from("{\"_type\":\"https://in-toto.io/Statement/v1\",\"subject\":[{");
    out.push_str(&format!(
        "\"name\":\"{}\",\"digest\":{{\"sha256\":\"{}\"}}",
        json_escape(stmt.report_name),
        json_escape(stmt.report_sha256)
    ));
    out.push_str(&format!(
        "}}],\"predicateType\":\"{PREDICATE_TYPE}\",\"predicate\":{{"
    ));
    out.push_str(&format!(
        "\"tool\":{{\"name\":\"crosscheck\",\"version\":\"{}\"}},\"mode\":\"{}\",\"exitCode\":{},\"summary\":{},\"claims\":[",
        env!("CARGO_PKG_VERSION"),
        stmt.mode,
        stmt.exit,
        stmt.summary
    ));
    for (n, c) in stmt.claims.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        out.push_str(&format!("{{\"line\":{}", c.line));
        if let Some(spec) = c.spec {
            out.push_str(&format!(",\"spec\":\"{}\"", json_escape(spec)));
        }
        if let Some(class) = c.class {
            out.push_str(&format!(",\"class\":\"{}\"", class));
        }
        if let Some(trust) = c.trust {
            out.push_str(&format!(",\"trust\":\"{}\"", trust));
        }
        out.push_str(&format!(
            ",\"status\":\"{}\",\"detail\":\"{}\"",
            c.status.label(),
            json_escape(c.detail)
        ));
        if let Some(ev) = c.evidence {
            out.push_str(&format!(",\"evidence\":{}", evidence_json(ev)));
        }
        out.push('}');
    }
    out.push(']');
    if stmt.manifest_sha256.is_some() || stmt.git_head.is_some() {
        out.push_str(",\"bundle\":{");
        let mut first = true;
        if let Some(m) = stmt.manifest_sha256 {
            out.push_str(&format!("\"manifestSha256\":\"{}\"", json_escape(m)));
            first = false;
        }
        if let Some(h) = stmt.git_head {
            if !first {
                out.push(',');
            }
            out.push_str(&format!("\"gitHead\":\"{}\"", json_escape(h)));
        }
        out.push('}');
    }
    out.push_str(&format!(",\"limit\":\"{}\"}}}}", json_escape(LIMIT_LINE)));
    out
}

/// The DSSE `payloadType` for an in-toto Statement.
const PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";

/// RFC 4648 base64, standard alphabet, with padding. The
/// envelope payload is the only encoding the CLI performs.
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0] as u32,
            chunk.get(1).copied().unwrap_or(0) as u32,
            chunk.get(2).copied().unwrap_or(0) as u32,
        ];
        let n = (b[0] << 16) | (b[1] << 8) | b[2];
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Wrap a Statement in a DSSE envelope (D22). Pure and
/// deterministic: the payload is the Statement's exact bytes
/// and the signatures array is empty, because signing is the
/// caller's step (D19). A signer applies the DSSE
/// pre-authentication encoding over the payload type and the
/// decoded payload with standard tooling.
fn build_envelope(statement: &str) -> String {
    format!(
        "{{\"payloadType\":\"{PAYLOAD_TYPE}\",\"payload\":\"{}\",\"signatures\":[]}}",
        base64_encode(statement.as_bytes())
    )
}

/// The attestation rendering a run prints: the bare Statement,
/// or its DSSE envelope when the envelope was asked for.
fn render_attestation(statement: String, dsse: bool) -> String {
    if dsse {
        build_envelope(&statement)
    } else {
        statement
    }
}

/// Lifts verify-mode results into the Statement claim shape.
fn verify_stmt_claims(results: &[ClaimResult]) -> Vec<StmtClaim<'_>> {
    results
        .iter()
        .map(|r| StmtClaim {
            line: r.line,
            spec: r.spec.as_deref(),
            class: None,
            trust: None,
            status: r.status,
            detail: &r.detail,
            evidence: r.evidence.as_ref(),
        })
        .collect()
}

/// Lifts extract-mode results into the Statement claim shape.
fn extract_stmt_claims(results: &[ExtractedResult]) -> Vec<StmtClaim<'_>> {
    results
        .iter()
        .map(|r| StmtClaim {
            line: r.line,
            spec: None,
            class: Some(r.class),
            trust: Some(r.trust.label()),
            status: r.status,
            detail: &r.detail,
            evidence: r.evidence.as_ref(),
        })
        .collect()
}

/// Parses the arguments, runs verify or extract, and prints the verdict.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str);
    if mode != Some("verify") && mode != Some("extract") {
        return usage();
    }
    let extract_mode = mode == Some("extract");
    let mut report: Option<PathBuf> = None;
    let mut bundle: Option<PathBuf> = None;
    let mut json = false;
    let mut attest = false;
    let mut attest_dsse = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--bundle" => {
                i += 1;
                if i >= args.len() {
                    return usage();
                }
                bundle = Some(PathBuf::from(&args[i]));
            }
            "--json" => json = true,
            "--attest" => attest = true,
            "--attest-dsse" => attest_dsse = true,
            other if !other.starts_with("--") && report.is_none() => {
                report = Some(PathBuf::from(other));
            }
            _ => return usage(),
        }
        i += 1;
    }
    let (Some(report_path), Some(bundle_dir)) = (report, bundle) else {
        return usage();
    };

    let report_text = match std::fs::read_to_string(&report_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read report {}: {e}", report_path.display());
            return ExitCode::from(66);
        }
    };
    if !Path::new(&bundle_dir).is_dir() {
        eprintln!("bundle {} is not a directory", bundle_dir.display());
        return ExitCode::from(66);
    }

    let repo_dir = bundle_dir.join("repo");
    let repo = if repo_dir.is_dir()
        && (repo_dir.join(".git").exists() || repo_dir.join("HEAD").exists())
    {
        Some(GitRepo { dir: repo_dir })
    } else {
        None
    };
    let repo_ref = repo.as_ref().map(|r| r as &dyn RepoFacts);
    // The attestation's pins on the evidence set, computed
    // only when the export is asked for: the bundle manifest's
    // digest when the bundle carries one, and the bundled
    // repository's head when it carries a repository.
    let (manifest_sha, git_head) = if attest || attest_dsse {
        (
            std::fs::read(bundle_dir.join("manifest.json"))
                .ok()
                .map(|bytes| sha256_hex(&bytes)),
            repo.as_ref().and_then(|r| r.head()),
        )
    } else {
        (None, None)
    };
    if extract_mode {
        // When the report file lives inside the bundle, it is
        // excluded from the evidence scans: a claim never
        // verifies against the report itself.
        let report_rel = report_path
            .canonicalize()
            .ok()
            .zip(bundle_dir.canonicalize().ok())
            .and_then(|(r, b)| r.strip_prefix(&b).map(Path::to_path_buf).ok());
        let extraction =
            verify_extracted(&report_text, &bundle_dir, repo_ref, report_rel.as_deref());
        if attest || attest_dsse {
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
            println!(
                "{}",
                render_attestation(
                    build_statement(&Statement {
                        mode: "extract",
                        report_name: &report_path.display().to_string(),
                        report_sha256: &sha256_hex(report_text.as_bytes()),
                        summary: &summary,
                        claims: &extract_stmt_claims(&extraction.results),
                        manifest_sha256: manifest_sha.as_deref(),
                        git_head: git_head.as_deref(),
                        exit: extraction.exit_code(),
                    }),
                    attest_dsse
                )
            );
            return ExitCode::from(extraction.exit_code() as u8);
        }
        let rows: Vec<Row> = extraction
            .results
            .iter()
            .map(|r| Row {
                line: r.line,
                class: Some(r.class),
                trust: Some(r.trust.label()),
                status: r.status,
                detail: &r.detail,
            })
            .collect();
        if json {
            print_json(
                &rows,
                "claims_extracted",
                extraction.claims_extracted(),
                extraction.exit_code(),
            );
        } else {
            print_text(&rows);
            let bad = extraction
                .results
                .iter()
                .filter(|r| r.trust == Trust::Trusted && r.status != Status::Ok)
                .count();
            println!(
                "claims extracted: {}, trusted not verified: {}, exit {}",
                extraction.claims_extracted(),
                bad,
                extraction.exit_code()
            );
            println!("{EXTRACT_LINE}");
            println!("{LIMIT_LINE}");
        }
        return ExitCode::from(extraction.exit_code() as u8);
    }
    let verdict = verify_report_repo(&report_text, &bundle_dir, repo_ref);
    if attest || attest_dsse {
        let statuses: Vec<Status> = verdict.results.iter().map(|r| r.status).collect();
        println!(
            "{}",
            render_attestation(
                build_statement(&Statement {
                    mode: "verify",
                    report_name: &report_path.display().to_string(),
                    report_sha256: &sha256_hex(report_text.as_bytes()),
                    summary: &status_counts(&statuses),
                    claims: &verify_stmt_claims(&verdict.results),
                    manifest_sha256: manifest_sha.as_deref(),
                    git_head: git_head.as_deref(),
                    exit: verdict.exit_code(),
                }),
                attest_dsse
            )
        );
        return ExitCode::from(verdict.exit_code() as u8);
    }
    let rows: Vec<Row> = verdict
        .results
        .iter()
        .map(|r| Row {
            line: r.line,
            class: None,
            trust: None,
            status: r.status,
            detail: &r.detail,
        })
        .collect();
    if json {
        print_json(
            &rows,
            "claims_checked",
            verdict.claims_checked(),
            verdict.exit_code(),
        );
    } else {
        print_text(&rows);
        let bad = verdict
            .results
            .iter()
            .filter(|r| r.status != Status::Ok)
            .count();
        println!(
            "claims checked: {}, not verified: {}, exit {}",
            verdict.claims_checked(),
            bad,
            verdict.exit_code()
        );
        println!("{LIMIT_LINE}");
    }
    ExitCode::from(verdict.exit_code() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_claims() -> (Vec<StmtClaim<'static>>, RecordEvidence) {
        let ev = RecordEvidence {
            path: "records/pr-452.json".to_string(),
            sha256: "a".repeat(64),
            fields: vec![
                (
                    "number".to_string(),
                    EvidenceValue::Number("452".to_string()),
                ),
                (
                    "state".to_string(),
                    EvidenceValue::Text("closed".to_string()),
                ),
                ("merged".to_string(), EvidenceValue::Bool(true)),
            ],
        };
        let claims = vec![
            StmtClaim {
                line: 3,
                spec: Some("pr 452 state == merged"),
                class: None,
                trust: None,
                status: Status::Ok,
                detail: "record shows the pull request merged",
                evidence: None,
            },
            StmtClaim {
                line: 5,
                spec: None,
                class: Some("commit"),
                trust: Some("trusted"),
                status: Status::Unverifiable,
                detail: "does not resolve in the bundled repository",
                evidence: None,
            },
        ];
        (claims, ev)
    }

    #[test]
    fn statement_renders_byte_identically_for_identical_inputs() {
        // A tripwire for the D19 determinism claim: the
        // renderer takes no clock, randomness, or unordered
        // input today, and this test fails the day one slips
        // in. The end-to-end claim (the binary printing the
        // same bytes on repeat runs) is proven by running the
        // built binary twice, as the D19 gate report records.
        let (mut claims, ev) = sample_claims();
        claims[0].evidence = Some(&ev);
        let summary = status_counts(&[Status::Ok, Status::Unverifiable]);
        let render = || {
            build_statement(&Statement {
                mode: "verify",
                report_name: "report.md",
                report_sha256: &"b".repeat(64),
                summary: &summary,
                claims: &claims,
                manifest_sha256: Some(&"c".repeat(64)),
                git_head: Some("abc1234"),
                exit: 3,
            })
        };
        assert_eq!(render(), render());
    }

    #[test]
    fn the_statement_carries_the_ruled_shape() {
        let (mut claims, ev) = sample_claims();
        claims[0].evidence = Some(&ev);
        let summary = status_counts(&[Status::Ok, Status::Unverifiable]);
        let out = build_statement(&Statement {
            mode: "verify",
            report_name: "report.md",
            report_sha256: &"b".repeat(64),
            summary: &summary,
            claims: &claims,
            manifest_sha256: None,
            git_head: None,
            exit: 3,
        });
        assert!(out.contains("\"_type\":\"https://in-toto.io/Statement/v1\""));
        assert!(out.contains(&format!("\"predicateType\":\"{PREDICATE_TYPE}\"")));
        assert!(out.contains("\"exitCode\":3"));
        assert!(out.contains("\"verified\":1"));
        assert!(out.contains("\"unverifiable\":1"));
        assert!(out.contains("\"spec\":\"pr 452 state == merged\""));
        assert!(out.contains("\"path\":\"records/pr-452.json\""));
        assert!(out.contains("\"number\":452"));
        assert!(out.contains("\"merged\":true"));
        // The ruled absence: no wall-clock time anywhere.
        assert!(!out.contains("timestamp"));
        assert!(!out.contains("\"time\""));
        // No bundle block when the bundle pins nothing.
        assert!(!out.contains("\"bundle\""));
    }

    /// A test-local decoder, written against the RFC rather
    /// than against the encoder, so the envelope tests check
    /// the encoder instead of agreeing with it.
    fn base64_decode(text: &str) -> Vec<u8> {
        let value = |c: u8| -> u32 {
            match c {
                b'A'..=b'Z' => (c - b'A') as u32,
                b'a'..=b'z' => (c - b'a') as u32 + 26,
                b'0'..=b'9' => (c - b'0') as u32 + 52,
                b'+' => 62,
                b'/' => 63,
                _ => panic!("not base64: {}", c as char),
            }
        };
        let bytes = text.as_bytes();
        assert_eq!(bytes.len() % 4, 0);
        let mut out = Vec::new();
        for chunk in bytes.chunks(4) {
            let pad = chunk.iter().filter(|c| **c == b'=').count();
            let n = (value(chunk[0]) << 18)
                | (value(chunk[1]) << 12)
                | (value(if pad == 2 { b'A' } else { chunk[2] }) << 6)
                | value(if pad >= 1 { b'A' } else { chunk[3] });
            out.push((n >> 16) as u8);
            if pad < 2 {
                out.push((n >> 8) as u8);
            }
            if pad < 1 {
                out.push(n as u8);
            }
        }
        out
    }

    #[test]
    fn base64_matches_the_rfc_4648_vectors() {
        // The vectors of RFC 4648 section 10, plus a case whose
        // encoding carries both non-alphanumeric characters.
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn the_envelope_carries_the_statement_bytes() {
        let (mut claims, ev) = sample_claims();
        claims[0].evidence = Some(&ev);
        let summary = status_counts(&[Status::Ok, Status::Unverifiable]);
        let statement = build_statement(&Statement {
            mode: "verify",
            report_name: "report.md",
            report_sha256: &"b".repeat(64),
            summary: &summary,
            claims: &claims,
            manifest_sha256: None,
            git_head: None,
            exit: 3,
        });
        let envelope = build_envelope(&statement);
        // The DSSE field set, in the spec's shape: the payload
        // type first, an empty signatures array last, and no
        // other fields.
        assert!(
            envelope
                .starts_with("{\"payloadType\":\"application/vnd.in-toto+json\",\"payload\":\"")
        );
        assert!(envelope.ends_with("\",\"signatures\":[]}"));
        assert_eq!(envelope.matches('"').count(), 10);
        // The payload decodes to the Statement's exact bytes:
        // the envelope wraps the --attest rendering, never a
        // re-rendering of it.
        let payload = envelope
            .split("\"payload\":\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the envelope carries a payload");
        assert_eq!(base64_decode(payload), statement.as_bytes());
    }

    #[test]
    fn the_envelope_is_deterministic_and_binds_its_statement() {
        // A tripwire of the same shape as the D19 determinism
        // test: the wrapper takes no clock, randomness, or
        // unordered input, and this fails the day one slips in.
        assert_eq!(build_envelope("{\"a\":1}"), build_envelope("{\"a\":1}"));
        // A different Statement wraps differently: the payload
        // is the content, not a constant.
        assert_ne!(build_envelope("{\"a\":1}"), build_envelope("{\"a\":2}"));
        // The renderer's two forms: bare unless the envelope
        // was asked for.
        assert_eq!(render_attestation("s".to_string(), false), "s");
        assert_eq!(
            render_attestation("s".to_string(), true),
            build_envelope("s")
        );
    }
}
