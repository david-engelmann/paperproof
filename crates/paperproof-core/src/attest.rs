//! Deterministic verdict attestation rendering: in-toto v1 Statements
//! (DECISIONS.md D19) and DSSE envelopes (DECISIONS.md D22).
//!
//! All rendering functions are pure and deterministic: identical inputs
//! produce byte-identical outputs with no wall-clock timestamps.

use crate::extract::ExtractedResult;
use crate::{ClaimResult, EvidenceValue, RecordEvidence, Status};

/// The semantic boundary notice printed with every verdict and carried inside
/// every attestation predicate (INV-7, D3).
pub const LIMIT_LINE: &str = "Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.";

/// The extraction standing notice printed in extract mode.
pub const EXTRACT_LINE: &str = "Note: extraction checks the claim classes the measurements support, each at its measured standing. The marker convention remains the complete path, and a claim the bundle cannot answer is unverifiable, not false.";

/// The versioned in-toto predicate type identifier. Per DECISIONS.md D22,
/// this identifier does not change across the repository rename to paperproof.
pub const PREDICATE_TYPE: &str =
    "https://github.com/david-engelmann/crosscheck/attestation/verdict/v1";

/// The DSSE payload type wrapping an in-toto Statement.
pub const PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";

/// Escapes a string for embedding inside a JSON double-quoted string.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// One claim as carried inside an in-toto Statement predicate: the union of
/// verify-mode and extract-mode fields, each emitted only when present.
#[derive(Debug, Clone)]
pub struct StmtClaim<'a> {
    /// One-based report line number.
    pub line: usize,
    /// Marker spec text in verify mode.
    pub spec: Option<&'a str>,
    /// Extracted claim class in extract mode.
    pub class: Option<&'a str>,
    /// Extracted trust standing in extract mode (`trusted` or `provisional`).
    pub trust: Option<&'a str>,
    /// Claim verdict status.
    pub status: Status,
    /// Human-readable verdict detail.
    pub detail: &'a str,
    /// Bundled host record evidence, when the claim read a record file.
    pub evidence: Option<&'a RecordEvidence>,
}

/// Everything an in-toto Verdict Statement renders, supplied by the caller.
#[derive(Debug, Clone)]
pub struct Statement<'a> {
    /// Verification mode (`"verify"` or `"extract"`).
    pub mode: &'a str,
    /// Report name as supplied by the caller.
    pub report_name: &'a str,
    /// SHA-256 hex digest of the report bytes.
    pub report_sha256: &'a str,
    /// Pre-formatted JSON summary object.
    pub summary: &'a str,
    /// Per-claim entries in report line order.
    pub claims: &'a [StmtClaim<'a>],
    /// Optional SHA-256 of the bundle `manifest.json` bytes.
    pub manifest_sha256: Option<&'a str>,
    /// Optional git HEAD commit of the bundled repository.
    pub git_head: Option<&'a str>,
    /// D5 verdict exit code.
    pub exit: i32,
}

/// Renders a [`RecordEvidence`] pin as canonical JSON.
pub fn evidence_json(ev: &RecordEvidence) -> String {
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

/// Counts statuses in fixed D19 key order (`verified`, `contradicted`,
/// `unverifiable`, `malformed`).
pub fn status_counts(statuses: &[Status]) -> String {
    let count = |want: Status| statuses.iter().filter(|s| **s == want).count();
    format!(
        "{{\"verified\":{},\"contradicted\":{},\"unverifiable\":{},\"malformed\":{}}}",
        count(Status::Ok),
        count(Status::Contradicted),
        count(Status::Unverifiable),
        count(Status::Malformed)
    )
}

/// Converts verify-mode results into [`StmtClaim`] rows.
pub fn verify_stmt_claims(results: &[ClaimResult]) -> Vec<StmtClaim<'_>> {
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

/// Converts extract-mode results into [`StmtClaim`] rows.
pub fn extract_stmt_claims(results: &[ExtractedResult]) -> Vec<StmtClaim<'_>> {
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

/// Renders a verdict as an unsigned in-toto v1 Statement (D19).
///
/// Pure and deterministic: identical inputs always produce byte-identical JSON
/// with no wall-clock timestamp.
///
/// ```
/// use paperproof_core::Status;
/// use paperproof_core::attest::{Statement, StmtClaim, build_statement, status_counts};
///
/// let claims = [StmtClaim {
///     line: 1,
///     spec: Some("exists notes.txt"),
///     class: None,
///     trust: None,
///     status: Status::Ok,
///     detail: "exists",
///     evidence: None,
/// }];
/// let summary = status_counts(&[Status::Ok]);
/// let stmt = build_statement(&Statement {
///     mode: "verify",
///     report_name: "report.md",
///     report_sha256: &"0".repeat(64),
///     summary: &summary,
///     claims: &claims,
///     manifest_sha256: None,
///     git_head: None,
///     exit: 0,
/// });
/// assert!(stmt.contains("\"https://in-toto.io/Statement/v1\""));
/// ```
pub fn build_statement(stmt: &Statement<'_>) -> String {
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
        "\"tool\":{{\"name\":\"paperproof\",\"version\":\"{}\"}},\"mode\":\"{}\",\"exitCode\":{},\"summary\":{},\"claims\":[",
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

/// Encodes `bytes` using RFC 4648 standard base64 with `=` padding.
pub fn base64_encode(bytes: &[u8]) -> String {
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

/// Wraps an in-toto Statement in an unsigned DSSE envelope (D22).
pub fn build_envelope(statement: &str) -> String {
    format!(
        "{{\"payloadType\":\"{PAYLOAD_TYPE}\",\"payload\":\"{}\",\"signatures\":[]}}",
        base64_encode(statement.as_bytes())
    )
}

/// Returns either the bare Statement or its DSSE envelope when `dsse` is true.
pub fn render_attestation(statement: String, dsse: bool) -> String {
    if dsse {
        build_envelope(&statement)
    } else {
        statement
    }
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
    fn statement_renders_byte_identically_for_identical_inputs() {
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
        assert!(out.contains("\"name\":\"paperproof\""));
        assert!(out.contains("\"exitCode\":3"));
        assert!(out.contains("\"verified\":1"));
        assert!(out.contains("\"unverifiable\":1"));
        assert!(out.contains("\"spec\":\"pr 452 state == merged\""));
        assert!(out.contains("\"path\":\"records/pr-452.json\""));
        assert!(out.contains("\"number\":452"));
        assert!(out.contains("\"merged\":true"));
        assert!(!out.contains("timestamp"));
        assert!(!out.contains("\"time\""));
        assert!(!out.contains("\"bundle\""));
    }

    #[test]
    fn base64_matches_the_rfc_4648_vectors() {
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
        let prefix = format!("{{\"payloadType\":\"{PAYLOAD_TYPE}\",\"payload\":\"");
        let suffix = "\",\"signatures\":[]}";
        assert!(envelope.starts_with(&prefix));
        assert!(envelope.ends_with(suffix));
        let b64 = &envelope[prefix.len()..envelope.len() - suffix.len()];
        assert_eq!(base64_decode(b64), statement.as_bytes());
    }

    #[test]
    fn the_envelope_is_deterministic_and_binds_its_statement() {
        let (claims, _) = sample_claims();
        let summary = status_counts(&[Status::Ok, Status::Unverifiable]);
        let make = |exit| {
            let stmt = build_statement(&Statement {
                mode: "verify",
                report_name: "report.md",
                report_sha256: &"b".repeat(64),
                summary: &summary,
                claims: &claims,
                manifest_sha256: None,
                git_head: None,
                exit,
            });
            build_envelope(&stmt)
        };
        assert_eq!(make(3), make(3));
        assert_ne!(make(3), make(1));
    }
}
