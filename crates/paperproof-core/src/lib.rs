//! Paperproof core: deterministic verification of agent work reports
//! against an evidence bundle.
//!
//! A report is a Markdown document. A line that begins with
//! `- CLAIM:` is a claim, and it must end with exactly one evidence
//! marker of one of these forms:
//!
//! - `[evidence: exists PATH]`
//! - `[evidence: size PATH == N]`
//! - `[evidence: sha256 PATH == HEX]`
//! - `[evidence: quote "SPAN" in PATH]`
//! - `[evidence: count "PATTERN" in PATH == N]`
//! - `[evidence: commit SHA]`
//! - `[evidence: ancestor A of B]`
//! - `[evidence: diff A..B files == N]`
//! - `[evidence: diff A..B touches PATH]`
//! - `[evidence: run FACT in PATH == N]`
//! - `[evidence: pr N state == merged]` or `== open`
//! - `[evidence: ci SHA state == success]` or `== failure`
//! - `[evidence: anneal NAME verdict == crate_verified|selected_unit_verified|failed]`
//! - `[evidence: anneal NAME assumptions == N]`
//! - `[evidence: anneal NAME sandbox == linux_bwrap|linux_landlock_seccomp]`
//! - `[evidence: anneal NAME input PATH sha256 == HEX]`
//!
//! A run fact is one of passed, failed, skipped, or exit, checked
//! against the tallies recorded in the cited log. The last tally
//! of that fact in the log is the record. A fact the log does not
//! record leaves the claim unverifiable; a tally that disagrees
//! contradicts it (DECISIONS.md D14). Pull request, CI, and Anneal
//! claims check against flat snapshots the bundle carries under `records/`.
//! A missing record is unverifiable, never a pass.
//!
//! The git forms check against the repository the bundle carries,
//! reached through the [`RepoFacts`] interface; the core itself
//! spawns no processes and reads no repository directly. A bundle
//! with no repository makes every git claim unverifiable.
//!
//! The [`extract`] module audits reports that carry no markers,
//! under the bundle-answers rule of DECISIONS.md D16.
//!
//! Paths resolve inside the bundle directory only. The count pattern
//! is a literal string, with a leading `^` anchoring it to the start
//! of a line; there is no regular expression engine in the core.
//! Nothing a report names is executed, and no network is used. See
//! DECISIONS.md and docs/INVARIANTS.md in the repository for the
//! contract this code implements.
//!
//! # Example
//!
//! Write a one-file bundle, then verify a report with one true claim
//! and one false one.
//!
//! ```
//! use paperproof_core::{Status, verify_report};
//!
//! let bundle = std::env::temp_dir().join(format!("paperproof-doc-{}", std::process::id()));
//! std::fs::create_dir_all(&bundle).unwrap();
//! std::fs::write(bundle.join("notes.txt"), "- build\n- test\n").unwrap();
//!
//! let report = "\
//! - CLAIM: the notes exist [evidence: exists notes.txt]
//! - CLAIM: the notes list three steps [evidence: count \"^- \" in notes.txt == 3]
//! ";
//! let verdict = verify_report(report, &bundle);
//!
//! assert_eq!(verdict.claims_checked(), 2);
//! assert_eq!(verdict.results[0].status, Status::Ok);
//! assert_eq!(verdict.results[1].status, Status::Contradicted);
//! assert_eq!(verdict.results[1].detail, "report says 3, recomputed 2");
//! assert_eq!(verdict.exit_code(), 1);
//!
//! std::fs::remove_dir_all(&bundle).unwrap();
//! ```

pub mod anneal;
pub mod attest;
pub mod extract;
pub mod sha256;

pub use anneal::AnnealVerdict;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};

/// The mechanical check a claim asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spec {
    /// The cited file is present inside the bundle. `[evidence: exists PATH]`
    Exists {
        /// Bundle-relative path of the cited file.
        path: String,
    },
    /// The cited file is exactly this many bytes. `[evidence: size PATH == N]`
    Size {
        /// Bundle-relative path of the cited file.
        path: String,
        /// The size the report states, in bytes.
        want: u64,
    },
    /// The SHA-256 of the cited file matches. `[evidence: sha256 PATH == HEX]`
    Sha256 {
        /// Bundle-relative path of the cited file.
        path: String,
        /// The digest the report states, as 64 lowercase hex characters.
        want: String,
    },
    /// The span appears word for word in the cited file.
    /// `[evidence: quote "SPAN" in PATH]`
    Quote {
        /// The quoted text, without its surrounding quotes.
        span: String,
        /// Bundle-relative path of the cited file.
        path: String,
    },
    /// The number of lines in the cited file that contain the pattern.
    /// `[evidence: count "PATTERN" in PATH == N]`
    Count {
        /// A literal string. A leading `^` anchors it to the start of a line.
        pattern: String,
        /// Bundle-relative path of the cited file.
        path: String,
        /// The count the report states.
        want: u64,
    },
    /// The identifier resolves to a commit in the bundled repository.
    /// `[evidence: commit SHA]`
    Commit {
        /// A commit identifier of 7 to 40 hex characters.
        sha: String,
    },
    /// The first commit is an ancestor of the second. `[evidence: ancestor A of B]`
    Ancestor {
        /// The claimed ancestor, 7 to 40 hex characters.
        anc: String,
        /// The claimed descendant, 7 to 40 hex characters.
        desc: String,
    },
    /// The diff between two commits touches exactly this many files.
    /// `[evidence: diff A..B files == N]`
    DiffFiles {
        /// The commit the diff starts from.
        a: String,
        /// The commit the diff ends at.
        b: String,
        /// The file count the report states.
        want: u64,
    },
    /// The diff between two commits touches the given path.
    /// `[evidence: diff A..B touches PATH]`
    DiffTouches {
        /// The commit the diff starts from.
        a: String,
        /// The commit the diff ends at.
        b: String,
        /// A repository-relative path that may not leave the repository.
        path: String,
    },
    /// The last tally of a run fact in the cited log equals the stated value.
    /// `[evidence: run FACT in PATH == N]`
    RunFact {
        /// Which tally the claim is about.
        fact: RunFact,
        /// Bundle-relative path of the cited log.
        path: String,
        /// The value the report states.
        want: u64,
    },
    /// The bundled host record for a pull request shows it merged or open.
    /// `[evidence: pr N state == merged]` or `== open`, read from
    /// `records/pr-N.json`.
    PrState {
        /// The pull request number.
        number: u64,
        /// True for `merged`, false for `open`.
        want_merged: bool,
    },
    /// The bundled CI record for a head commit shows the stated conclusion.
    /// `[evidence: ci SHA state == success]` or `== failure`, read from
    /// `records/ci-SHA.json`.
    CiState {
        /// The head commit the run was for, 7 to 40 hex characters.
        sha: String,
        /// Either `success` or `failure`.
        want: String,
    },
    /// The bundled `google/anneal` Receipt Schema v3 snapshot records the stated verdict.
    /// `[evidence: anneal NAME verdict == crate_verified|selected_unit_verified|failed]`,
    /// read from `records/anneal-NAME.json`.
    AnnealVerdict {
        /// Snapshot identifier matching `records/anneal-NAME.json`.
        name: String,
        /// Expected base verdict.
        want: AnnealVerdict,
    },
    /// The bundled `google/anneal` Receipt Schema v3 snapshot lists `N` assumptions.
    /// `[evidence: anneal NAME assumptions == N]`, read from `records/anneal-NAME.json`.
    AnnealAssumptions {
        /// Snapshot identifier matching `records/anneal-NAME.json`.
        name: String,
        /// Expected number of entries in `assumptions`.
        want: u64,
    },
    /// The bundled `google/anneal` Receipt Schema v3 snapshot ran Lean inside the named sandbox.
    /// `[evidence: anneal NAME sandbox == linux_bwrap|linux_landlock_seccomp]`,
    /// read from `records/anneal-NAME.json`.
    AnnealSandbox {
        /// Snapshot identifier matching `records/anneal-NAME.json`.
        name: String,
        /// Expected `elaboration_sandbox` backend (`linux_bwrap` or `linux_landlock_seccomp`).
        want: String,
    },
    /// The bundled `google/anneal` Receipt Schema v3 snapshot pins the named input source digest.
    /// `[evidence: anneal NAME input PATH sha256 == HEX]`, read from `records/anneal-NAME.json`.
    AnnealInputSha256 {
        /// Snapshot identifier matching `records/anneal-NAME.json`.
        name: String,
        /// Bundle/receipt relative source path matching `sources[].relative_path`.
        path: String,
        /// Expected 64-character lowercase SHA-256 hex digest.
        want: String,
    },
}

/// One fact a run log can record, per DECISIONS.md D14.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunFact {
    /// A number followed by the word `passed`, as in `12 passed`.
    Passed,
    /// A number followed by the word `failed`.
    Failed,
    /// A number followed by the word `skipped`.
    Skipped,
    /// `exit N` or `exited N`, optionally with the word `code` before the
    /// number.
    Exit,
}

impl RunFact {
    /// The lowercase word a run log uses for this fact, such as `passed`.
    fn word(self) -> &'static str {
        match self {
            RunFact::Passed => "passed",
            RunFact::Failed => "failed",
            RunFact::Skipped => "skipped",
            RunFact::Exit => "exit",
        }
    }
}

/// A three-way fact from the bundled repository: the fact holds,
/// it does not hold, or it cannot be determined from the evidence
/// the bundle carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tri {
    /// The fact holds in the bundled repository.
    Yes,
    /// The fact does not hold.
    No,
    /// The bundle cannot answer, for example because an identifier does not
    /// resolve or there is no repository.
    Unknown,
}

/// Facts about the repository a bundle carries. The core asks only
/// these questions; how the answers are produced (the CLI uses the
/// auditor's git against the bundled repository) is an adapter
/// concern. Identifiers handed to an implementation have already
/// been validated as hex of bounded length by the core.
///
/// An implementation can answer from any source. This one knows a
/// single commit and no history.
///
/// ```
/// use paperproof_core::{RepoFacts, Status, Tri, verify_report_repo};
///
/// struct OneCommit;
///
/// impl RepoFacts for OneCommit {
///     fn resolves_to_commit(&self, sha: &str) -> Tri {
///         if "0d1b555197dae32f1a1eda65898765d72513792f".starts_with(sha) {
///             Tri::Yes
///         } else {
///             Tri::No
///         }
///     }
///     fn is_ancestor(&self, _anc: &str, _desc: &str) -> Tri {
///         Tri::Unknown
///     }
///     fn diff_files(&self, _a: &str, _b: &str) -> Option<Vec<String>> {
///         None
///     }
/// }
///
/// let report = "\
/// - CLAIM: the budget commit exists [evidence: commit 0d1b555197da]
/// - CLAIM: an older commit is in its history [evidence: ancestor c4d71fb82be3 of 0d1b555197da]
/// ";
/// let verdict = verify_report_repo(report, std::path::Path::new("."), Some(&OneCommit));
///
/// assert_eq!(verdict.results[0].status, Status::Ok);
/// assert_eq!(verdict.results[1].status, Status::Unverifiable);
/// assert_eq!(verdict.exit_code(), 3);
/// ```
pub trait RepoFacts {
    /// Does `sha` resolve to exactly one commit object?
    fn resolves_to_commit(&self, sha: &str) -> Tri;
    /// Is `anc` an ancestor of `desc`? Unknown if either side does
    /// not resolve.
    fn is_ancestor(&self, anc: &str, desc: &str) -> Tri;
    /// The files the diff between `a` and `b` touches, as
    /// repository-relative paths. None if the diff cannot be
    /// determined (either side unresolvable, or no repository).
    fn diff_files(&self, a: &str, b: &str) -> Option<Vec<String>>;
}

/// How one claim came out against the evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The evidence confirms the claim.
    Ok,
    /// The evidence disagrees with the claim.
    Contradicted,
    /// The bundle does not carry the evidence the claim needs. This is never
    /// treated as a pass.
    Unverifiable,
    /// The claim line or its marker cannot be parsed, or a path leaves the
    /// bundle.
    Malformed,
}

impl Status {
    /// The uppercase word the command line prints for this status, such as
    /// `OK` or `CONTRADICTED`.
    ///
    /// ```
    /// use paperproof_core::Status;
    ///
    /// assert_eq!(Status::Ok.label(), "OK");
    /// assert_eq!(Status::Unverifiable.label(), "UNVERIFIABLE");
    /// ```
    pub fn label(self) -> &'static str {
        match self {
            Status::Ok => "OK",
            Status::Contradicted => "CONTRADICTED",
            Status::Unverifiable => "UNVERIFIABLE",
            Status::Malformed => "MALFORMED",
        }
    }
}

/// A value in a bundled host record, carried into an
/// attestation's evidence entry with its JSON type intact.
#[derive(Debug, Clone, PartialEq)]
pub enum EvidenceValue {
    /// A JSON string.
    Text(String),
    /// A JSON boolean.
    Bool(bool),
    /// A JSON number, kept in its canonical printed form.
    Number(String),
}

/// The bundled host record a claim was checked against: its
/// path inside the bundle, the SHA-256 of its exact bytes,
/// and the flat fields the verdict read, in the order the
/// record keys are listed. Carried on results so an export
/// can pin the evidence the verdict rested on
/// (docs/ATTESTATION-EXPORT.md).
#[derive(Debug, Clone)]
pub struct RecordEvidence {
    /// Bundle-relative path of the record file.
    pub path: String,
    /// SHA-256 of the record file's exact bytes, as lowercase hex.
    pub sha256: String,
    /// The fields the verdict read, as key and value pairs.
    pub fields: Vec<(String, EvidenceValue)>,
}

/// The record fields a pull request verdict reads, in the
/// order an evidence entry carries them.
pub(crate) const PR_RECORD_KEYS: [&str; 3] = ["number", "state", "merged"];

/// The record fields a CI verdict reads, in the order an
/// evidence entry carries them.
pub(crate) const CI_RECORD_KEYS: [&str; 3] = ["head_sha", "status", "conclusion"];

/// Build the evidence entry for a record file's bytes: the
/// digest of the exact bytes, plus whichever of `keys` the
/// record carries, typed as the flat reader found them.
pub(crate) fn record_evidence(path: &str, bytes: &[u8], keys: &[&str]) -> RecordEvidence {
    let text = String::from_utf8_lossy(bytes);
    let mut fields = Vec::new();
    for key in keys {
        if let Some(value) = flat_field(&text, key) {
            fields.push((
                (*key).to_string(),
                match value {
                    FlatVal::Str(s) => EvidenceValue::Text(s),
                    FlatVal::Bool(b) => EvidenceValue::Bool(b),
                    // The flat reader accepts tokens JSON would
                    // not print (a leading plus, leading zeros);
                    // the evidence carries the canonical form,
                    // so an export always renders a valid JSON
                    // number.
                    FlatVal::Num(n) => {
                        EvidenceValue::Number(n.parse::<i64>().map(|v| v.to_string()).unwrap_or(n))
                    }
                },
            ));
        }
    }
    RecordEvidence {
        path: path.to_string(),
        sha256: sha256::sha256_hex(bytes),
        fields,
    }
}

/// The outcome for one claim line.
#[derive(Debug, Clone)]
pub struct ClaimResult {
    /// One-based line number of the claim in the report.
    pub line: usize,
    /// How the claim came out.
    pub status: Status,
    /// A short human-readable reason, as the command line prints it.
    pub detail: String,
    /// The marker's spec text as written, for the attestation
    /// export; None when the claim carried no marker.
    pub spec: Option<String>,
    /// The bundled record the verdict rested on, when the
    /// claim is record-backed and the record was read.
    pub evidence: Option<RecordEvidence>,
}

/// The outcome for a whole report. The exit code follows the
/// precedence in DECISIONS.md D5: contradicted first, then
/// unverifiable, then malformed.
#[derive(Debug, Clone)]
pub struct Verdict {
    /// One result per claim line, in report order.
    pub results: Vec<ClaimResult>,
}

impl Verdict {
    /// The number of claim lines checked.
    pub fn claims_checked(&self) -> usize {
        self.results.len()
    }

    /// The process exit code for this verdict. 0 means every claim verified,
    /// 1 means at least one is contradicted, 3 means at least one is
    /// unverifiable, and 2 means at least one is malformed. When several
    /// apply, the first in that order of precedence wins (1, then 3, then 2).
    pub fn exit_code(&self) -> i32 {
        if self
            .results
            .iter()
            .any(|r| r.status == Status::Contradicted)
        {
            1
        } else if self
            .results
            .iter()
            .any(|r| r.status == Status::Unverifiable)
        {
            3
        } else if self.results.iter().any(|r| r.status == Status::Malformed) {
            2
        } else {
            0
        }
    }
}

/// Parses the text inside an `[evidence: ...]` marker into a [`Spec`].
fn parse_spec(spec: &str) -> Result<Spec, String> {
    let spec = spec.trim();
    if let Some(path) = spec.strip_prefix("exists ") {
        return Ok(Spec::Exists {
            path: path.trim().to_string(),
        });
    }
    if let Some(rest) = spec.strip_prefix("size ") {
        let (path, want) = split_eq(rest)?;
        let want = want
            .parse::<u64>()
            .map_err(|_| "size is not a number".to_string())?;
        return Ok(Spec::Size { path, want });
    }
    if let Some(rest) = spec.strip_prefix("sha256 ") {
        let (path, want) = split_eq(rest)?;
        if want.len() != 64 || !want.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("sha256 value is not 64 hex characters".to_string());
        }
        return Ok(Spec::Sha256 {
            path,
            want: want.to_lowercase(),
        });
    }
    if let Some(rest) = spec.strip_prefix("quote ") {
        let (span, path) = split_quoted(rest, " in ")?;
        return Ok(Spec::Quote { span, path });
    }
    if let Some(rest) = spec.strip_prefix("count ") {
        let (pattern, rest) = split_quoted_raw(rest)?;
        let rest = rest
            .strip_prefix(" in ")
            .ok_or("count marker missing ' in '")?;
        let (path, want) = split_eq(rest)?;
        let want = want
            .parse::<u64>()
            .map_err(|_| "count is not a number".to_string())?;
        return Ok(Spec::Count {
            pattern,
            path,
            want,
        });
    }
    if let Some(rest) = spec.strip_prefix("commit ") {
        let sha = rest.trim().to_string();
        if !valid_sha(&sha) {
            return Err("commit identifier is not 7 to 40 hex characters".to_string());
        }
        return Ok(Spec::Commit { sha });
    }
    if let Some(rest) = spec.strip_prefix("ancestor ") {
        let (anc, desc) = rest
            .split_once(" of ")
            .ok_or("ancestor marker missing ' of '")?;
        let (anc, desc) = (anc.trim().to_string(), desc.trim().to_string());
        if !valid_sha(&anc) || !valid_sha(&desc) {
            return Err("ancestor identifiers are not 7 to 40 hex characters".to_string());
        }
        return Ok(Spec::Ancestor { anc, desc });
    }
    if let Some(rest) = spec.strip_prefix("diff ") {
        let (a, rest) = rest.split_once("..").ok_or("diff marker missing '..'")?;
        let (b, tail) = rest
            .split_once(' ')
            .ok_or("diff marker missing its claim")?;
        let (a, b) = (a.trim().to_string(), b.trim().to_string());
        if !valid_sha(&a) || !valid_sha(&b) {
            return Err("diff identifiers are not 7 to 40 hex characters".to_string());
        }
        if let Some(num) = tail.strip_prefix("files == ") {
            let want = num
                .trim()
                .parse::<u64>()
                .map_err(|_| "diff file count is not a number".to_string())?;
            return Ok(Spec::DiffFiles { a, b, want });
        }
        if let Some(path) = tail.strip_prefix("touches ") {
            let path = path.trim();
            let p = Path::new(path);
            if p.is_absolute()
                || p.components().any(|c| {
                    matches!(
                        c,
                        Component::ParentDir | Component::RootDir | Component::Prefix(_)
                    )
                })
            {
                return Err("diff path escapes the repository".to_string());
            }
            let norm = validate_rel_path(path)
                .map_err(|_| "diff path escapes the repository".to_string())?;
            return Ok(Spec::DiffTouches { a, b, path: norm });
        }
        return Err("diff marker is neither 'files == N' nor 'touches PATH'".to_string());
    }
    if let Some(rest) = spec.strip_prefix("run ") {
        let (fact_word, rest) = rest.split_once(' ').ok_or("run marker missing its log")?;
        let fact = match fact_word {
            "passed" => RunFact::Passed,
            "failed" => RunFact::Failed,
            "skipped" => RunFact::Skipped,
            "exit" => RunFact::Exit,
            _ => return Err(format!("unknown run fact: {fact_word}")),
        };
        let rest = rest
            .strip_prefix("in ")
            .ok_or("run marker missing ' in '")?;
        let (path, want) = split_eq(rest)?;
        let want = want
            .parse::<u64>()
            .map_err(|_| "run fact value is not a number".to_string())?;
        return Ok(Spec::RunFact { fact, path, want });
    }
    if let Some(rest) = spec.strip_prefix("pr ") {
        let (num, want) = split_eq(rest)?;
        let number = num
            .strip_suffix(" state")
            .ok_or("pr marker missing ' state'")?
            .parse::<u64>()
            .map_err(|_| "pr number is not a number".to_string())?;
        let want_merged = match want.as_str() {
            "merged" => true,
            "open" => false,
            _ => return Err(format!("unknown pr state: {want}")),
        };
        return Ok(Spec::PrState {
            number,
            want_merged,
        });
    }
    if let Some(rest) = spec.strip_prefix("ci ") {
        let (sha, want) = split_eq(rest)?;
        let sha = sha
            .strip_suffix(" state")
            .ok_or("ci marker missing ' state'")?
            .to_string();
        if !valid_sha(&sha) {
            return Err("ci identifier is not 7 to 40 hex characters".to_string());
        }
        if want != "success" && want != "failure" {
            return Err(format!("unknown ci state: {want}"));
        }
        return Ok(Spec::CiState { sha, want });
    }
    if let Some(rest) = spec.strip_prefix("anneal ") {
        let trimmed = rest.trim();
        let (raw_name, tail) = trimmed
            .split_once(char::is_whitespace)
            .ok_or("anneal marker missing predicate after receipt name")?;
        let name = anneal::valid_anneal_name(raw_name)?;
        let tail = tail.trim_start();
        if let Some(after) = tail.strip_prefix("verdict") {
            let after = after.trim_start();
            let rhs = after
                .strip_prefix("==")
                .ok_or("anneal verdict marker missing '=='")?
                .trim();
            let want = match rhs {
                "crate_verified" => AnnealVerdict::CrateVerified,
                "selected_unit_verified" => AnnealVerdict::SelectedUnitVerified,
                "failed" => AnnealVerdict::Failed,
                _ => return Err(format!("unknown anneal verdict: {rhs}")),
            };
            return Ok(Spec::AnnealVerdict { name, want });
        }
        if let Some(after) = tail.strip_prefix("assumptions") {
            let after = after.trim_start();
            let rhs = after
                .strip_prefix("==")
                .ok_or("anneal assumptions marker missing '=='")?
                .trim();
            let want = rhs
                .parse::<u64>()
                .map_err(|_| "anneal assumptions count is not a number".to_string())?;
            return Ok(Spec::AnnealAssumptions { name, want });
        }
        if let Some(after) = tail.strip_prefix("sandbox") {
            let after = after.trim_start();
            let rhs = after
                .strip_prefix("==")
                .ok_or("anneal sandbox marker missing '=='")?
                .trim();
            if rhs != "linux_bwrap" && rhs != "linux_landlock_seccomp" {
                return Err(format!(
                    "unknown or unpermitted anneal sandbox target: {rhs}"
                ));
            }
            return Ok(Spec::AnnealSandbox {
                name,
                want: rhs.to_string(),
            });
        }
        if let Some(after) = tail.strip_prefix("input ") {
            let (left, rhs) = split_eq(after)?;
            let raw_path = left
                .strip_suffix(" sha256")
                .ok_or("anneal input marker missing ' sha256'")?
                .trim();
            let path = validate_rel_path(raw_path)?;
            if rhs.len() != 64 || !rhs.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("anneal input sha256 value is not 64 hex characters".to_string());
            }
            return Ok(Spec::AnnealInputSha256 {
                name,
                path,
                want: rhs.to_ascii_lowercase(),
            });
        }
        return Err(format!("unknown anneal marker clause: {tail}"));
    }
    Err(format!("unrecognised evidence marker: {spec}"))
}

/// True when `s` is 7 to 40 ASCII hex characters.
fn valid_sha(s: &str) -> bool {
    (7..=40).contains(&s.len()) && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Splits `LEFT == RIGHT` on the first ` == `.
fn split_eq(rest: &str) -> Result<(String, String), String> {
    let (a, b) = rest
        .split_once(" == ")
        .ok_or_else(|| "marker missing ' == '".to_string())?;
    Ok((a.trim().to_string(), b.trim().to_string()))
}

/// Reads a quoted string, then requires `sep` and returns the span and
/// the remainder.
fn split_quoted(rest: &str, sep: &str) -> Result<(String, String), String> {
    let (quoted, tail) = split_quoted_raw(rest)?;
    let tail = tail
        .strip_prefix(sep)
        .ok_or_else(|| format!("marker missing '{sep}'"))?;
    Ok((quoted, tail.trim().to_string()))
}

/// Reads a double-quoted string and returns it with the unparsed tail.
fn split_quoted_raw(rest: &str) -> Result<(String, String), String> {
    let rest = rest.strip_prefix('"').ok_or("expected opening quote")?;
    let end = rest.find('"').ok_or("unterminated quoted string")?;
    Ok((rest[..end].to_string(), rest[end + 1..].to_string()))
}

/// Error returned when reading a cited file from a [`BundleSource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleReadError {
    /// The cited path escapes the bundle or is syntactically invalid (INV-5).
    Malformed(String),
    /// The cited file is absent from the bundle.
    Missing,
    /// The cited file exists on disk but could not be read.
    Unreadable(String),
}

impl BundleReadError {
    fn into_verdict(self) -> (Status, String) {
        match self {
            BundleReadError::Malformed(e) => (Status::Malformed, e),
            BundleReadError::Missing => (Status::Unverifiable, "cited file missing".to_string()),
            BundleReadError::Unreadable(e) => {
                (Status::Unverifiable, format!("cited file unreadable: {e}"))
            }
        }
    }
}

/// Read-only source of evidence bytes inside a bundle.
///
/// Implementations enforce bundle path containment (INV-5) and never execute
/// anything a report names (INV-1). [`FsBundle`] reads a local directory and
/// [`MemoryBundle`] reads an in-memory map for `wasm32` targets and tests.
pub trait BundleSource {
    /// Reads the raw bytes of a bundle-relative path.
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>, BundleReadError>;

    /// Lists all non-symlink, non-`.git` bundle-relative paths in sorted order,
    /// normalized with `/` separators.
    fn list_files(&self) -> Vec<String>;

    /// Reports whether `rel_path` exists as a readable file in the bundle.
    fn file_exists(&self, rel_path: &str) -> Result<bool, BundleReadError> {
        match self.read_file(rel_path) {
            Ok(_) => Ok(true),
            Err(BundleReadError::Missing) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// Normalizes a relative path string with `/` separators and without leading `./`.
pub(crate) fn normalize_rel_path(raw: &str) -> String {
    validate_rel_path(raw).unwrap_or_else(|_| {
        raw.trim()
            .replace('\\', "/")
            .trim_start_matches("./")
            .to_string()
    })
}

/// Validates and normalizes a bundle-relative path using `/` separators.
///
/// Rejects empty paths, NUL bytes, leading slashes or backslashes, Windows
/// drive prefixes, and any `..` traversal component (INV-5).
pub(crate) fn validate_rel_path(cited: &str) -> Result<String, String> {
    let trimmed = cited.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("cited path escapes the bundle".to_string());
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err("cited path escapes the bundle".to_string());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err("cited path escapes the bundle".to_string());
    }
    let mut parts = Vec::new();
    for seg in trimmed.split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err("cited path escapes the bundle".to_string());
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        return Err("cited path escapes the bundle".to_string());
    }
    Ok(parts.join("/"))
}

/// Resolves `cited` inside `bundle`, refusing absolute paths, `..`, and symlinks.
fn contained_fs(bundle: &Path, cited: &str) -> Result<PathBuf, String> {
    let norm = validate_rel_path(cited)?;
    let mut cur = bundle.to_path_buf();
    for seg in norm.split('/') {
        cur.push(seg);
        if let Ok(meta) = std::fs::symlink_metadata(&cur)
            && meta.file_type().is_symlink()
        {
            return Err("cited path traverses a symlink".to_string());
        }
    }
    Ok(cur)
}

/// Filesystem-backed [`BundleSource`] reading a bundle directory strictly
/// inside its root without following symlinks.
#[derive(Debug, Clone)]
pub struct FsBundle {
    root: PathBuf,
}

impl FsBundle {
    /// Wraps `root` as a read-only filesystem bundle.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl BundleSource for FsBundle {
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>, BundleReadError> {
        let path = contained_fs(&self.root, rel_path).map_err(|e| {
            if e == "cited path traverses a symlink" {
                BundleReadError::Missing
            } else {
                BundleReadError::Malformed(e)
            }
        })?;
        if !path.is_file() {
            return Err(BundleReadError::Missing);
        }
        std::fs::read(&path).map_err(|e| BundleReadError::Unreadable(e.to_string()))
    }

    fn list_files(&self) -> Vec<String> {
        const MAX_DEPTH: usize = 32;
        let mut files = Vec::new();
        let mut stack: Vec<(PathBuf, usize)> = vec![(self.root.clone(), 0)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > MAX_DEPTH {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                if file_type.is_symlink() {
                    continue;
                }
                let path = entry.path();
                if file_type.is_dir() {
                    if entry.file_name().to_string_lossy() != ".git" {
                        stack.push((path, depth + 1));
                    }
                } else if file_type.is_file()
                    && let Ok(rel) = path.strip_prefix(&self.root)
                {
                    files.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        files.sort();
        files
    }

    fn file_exists(&self, rel_path: &str) -> Result<bool, BundleReadError> {
        let path = contained_fs(&self.root, rel_path).map_err(|e| {
            if e == "cited path traverses a symlink" {
                BundleReadError::Missing
            } else {
                BundleReadError::Malformed(e)
            }
        })?;
        Ok(path.is_file())
    }
}

/// Pure in-memory [`BundleSource`] safe for `wasm32` targets and unit tests.
#[derive(Debug, Clone, Default)]
pub struct MemoryBundle {
    files: BTreeMap<String, Vec<u8>>,
}

impl MemoryBundle {
    /// Creates an empty in-memory bundle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a file after validating and normalizing its bundle-relative path.
    pub fn insert(&mut self, rel_path: &str, bytes: impl Into<Vec<u8>>) -> Result<(), String> {
        let norm = validate_rel_path(rel_path)?;
        self.files.insert(norm, bytes.into());
        Ok(())
    }

    /// Builds a bundle from `(path, bytes)` pairs.
    pub fn from_files<I, P, B>(iter: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = (P, B)>,
        P: AsRef<str>,
        B: Into<Vec<u8>>,
    {
        let mut bundle = Self::new();
        for (p, b) in iter {
            bundle.insert(p.as_ref(), b)?;
        }
        Ok(bundle)
    }
}

impl BundleSource for MemoryBundle {
    fn read_file(&self, rel_path: &str) -> Result<Vec<u8>, BundleReadError> {
        let norm = validate_rel_path(rel_path).map_err(BundleReadError::Malformed)?;
        self.files
            .get(&norm)
            .cloned()
            .ok_or(BundleReadError::Missing)
    }

    fn list_files(&self) -> Vec<String> {
        self.files
            .keys()
            .filter(|k| !k.starts_with(".git/") && *k != ".git")
            .cloned()
            .collect()
    }

    fn file_exists(&self, rel_path: &str) -> Result<bool, BundleReadError> {
        let norm = validate_rel_path(rel_path).map_err(BundleReadError::Malformed)?;
        Ok(self.files.contains_key(&norm))
    }
}

/// In-memory [`RepoFacts`] implementation for tests, MCP inline verification,
/// and the client-side WebAssembly Verdict Studio.
#[derive(Debug, Clone, Default)]
pub struct MemoryRepo {
    /// Full commit hashes known to this virtual repository.
    pub commits: BTreeSet<String>,
    /// Parent edges mapping `child_sha -> [parent_sha, ...]`.
    pub parents: BTreeMap<String, Vec<String>>,
    /// Precomputed file lists for `(from_sha, to_sha)` commit pairs.
    pub diffs: BTreeMap<(String, String), Vec<String>>,
    /// Optional HEAD commit hash.
    pub head: Option<String>,
}

impl MemoryRepo {
    /// Creates an empty virtual repository.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves an unambiguous 7..=40 hex prefix against `commits`.
    pub fn resolve(&self, sha: &str) -> Option<String> {
        let low = sha.to_lowercase();
        let matches: Vec<&String> = self
            .commits
            .iter()
            .filter(|c| c.to_lowercase().starts_with(&low))
            .collect();
        if matches.len() == 1 {
            Some(matches[0].clone())
        } else {
            None
        }
    }
}

impl RepoFacts for MemoryRepo {
    fn resolves_to_commit(&self, sha: &str) -> Tri {
        if self.resolve(sha).is_some() {
            Tri::Yes
        } else {
            Tri::No
        }
    }

    fn is_ancestor(&self, anc: &str, desc: &str) -> Tri {
        let (Some(anc), Some(desc)) = (self.resolve(anc), self.resolve(desc)) else {
            return Tri::Unknown;
        };
        let mut stack = vec![desc];
        let mut seen = HashSet::new();
        while let Some(cur) = stack.pop() {
            if cur == anc {
                return Tri::Yes;
            }
            if seen.insert(cur.clone())
                && let Some(ps) = self.parents.get(&cur)
            {
                stack.extend(ps.iter().cloned());
            }
        }
        Tri::No
    }

    fn diff_files(&self, a: &str, b: &str) -> Option<Vec<String>> {
        let (Some(a), Some(b)) = (self.resolve(a), self.resolve(b)) else {
            return None;
        };
        if let Some(files) = self.diffs.get(&(a.clone(), b.clone())) {
            return Some(files.clone());
        }
        self.diffs
            .iter()
            .find(|((ka, kb), _)| {
                (ka == &a || ka.starts_with(&a)) && (kb == &b || kb.starts_with(&b))
            })
            .map(|(_, v)| v.clone())
    }
}

/// Reads the cited file from the bundle source.
pub(crate) fn read_cited_source(
    bundle: &dyn BundleSource,
    cited: &str,
) -> Result<Vec<u8>, (Status, String)> {
    bundle
        .read_file(cited)
        .map_err(BundleReadError::into_verdict)
}

/// Checks a commit, ancestor, or diff claim against `repo`. Missing or
/// unusable repository facts come out unverifiable.
fn check_git(spec: &Spec, repo: Option<&dyn RepoFacts>) -> (Status, String) {
    let Some(repo) = repo else {
        return (
            Status::Unverifiable,
            "bundle carries no repository".to_string(),
        );
    };
    match spec {
        Spec::Commit { sha } => match repo.resolves_to_commit(sha) {
            Tri::Yes => (Status::Ok, "commit resolves".to_string()),
            Tri::No | Tri::Unknown => (
                Status::Unverifiable,
                "cited commit does not resolve in the bundled repository".to_string(),
            ),
        },
        Spec::Ancestor { anc, desc } => match repo.is_ancestor(anc, desc) {
            Tri::Yes => (Status::Ok, "ancestry holds".to_string()),
            Tri::No => (
                Status::Contradicted,
                "cited commit is not an ancestor of the cited descendant".to_string(),
            ),
            Tri::Unknown => (
                Status::Unverifiable,
                "ancestry cannot be determined from the bundled repository".to_string(),
            ),
        },
        Spec::DiffFiles { a, b, want } => match repo.diff_files(a, b) {
            Some(files) => {
                let actual = files.len() as u64;
                if actual == *want {
                    (Status::Ok, format!("diff touches {actual} files"))
                } else {
                    (
                        Status::Contradicted,
                        format!("report says {want} files, diff touches {actual}"),
                    )
                }
            }
            None => (
                Status::Unverifiable,
                "diff cannot be determined from the bundled repository".to_string(),
            ),
        },
        Spec::DiffTouches { a, b, path } => match repo.diff_files(a, b) {
            Some(files) => {
                if files.iter().any(|f| f.replace('\\', "/") == *path) {
                    (Status::Ok, "path is in the diff".to_string())
                } else {
                    (
                        Status::Contradicted,
                        "path is not among the files the diff touches".to_string(),
                    )
                }
            }
            None => (
                Status::Unverifiable,
                "diff cannot be determined from the bundled repository".to_string(),
            ),
        },
        _ => unreachable!("check_git called with a non-git spec"),
    }
}

/// The last tally of `fact` recorded in a run log, per D14. A
/// tally is a number token immediately followed by the fact word
/// (for exit, an `exit` or `exited` token followed by a number,
/// optionally through the word `code`). Logs append, so the last
/// match is the run's record.
fn last_tally(text: &str, fact: RunFact) -> Option<u64> {
    let mut found = None;
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for (i, tok) in tokens.iter().enumerate() {
            if fact == RunFact::Exit {
                if *tok == "exit" || *tok == "exited" {
                    if let Some(v) = tokens.get(i + 1).and_then(|t| t.parse::<u64>().ok()) {
                        found = Some(v);
                    } else if tokens.get(i + 1).map(|t| t.trim_end_matches(':')) == Some("code")
                        && let Some(v) = tokens.get(i + 2).and_then(|t| t.parse::<u64>().ok())
                    {
                        found = Some(v);
                    }
                }
            } else if let Ok(v) = tok.parse::<u64>()
                && let Some(next) = tokens.get(i + 1)
            {
                let word = next.trim_end_matches([';', ',', '.', ':']);
                if word == fact.word() {
                    found = Some(v);
                }
            }
        }
    }
    found
}

/// One value in a flat host record, per D14. Records are single
/// JSON objects with flat fields; this reader is deliberately
/// only that, and a nested payload must be trimmed to a flat
/// record when the bundle is assembled.
#[derive(Debug, PartialEq)]
enum FlatVal {
    Str(String),
    Bool(bool),
    Num(String),
}

/// Reads a top-level JSON field from a flat record, keeping its type.
fn flat_field(text: &str, key: &str) -> Option<FlatVal> {
    let needle = format!("\"{key}\"");
    let at = text.find(&needle)? + needle.len();
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start();
    if let Some(s) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = s.chars();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => {
                    let e = chars.next()?;
                    out.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        _ => e,
                    });
                }
                c => out.push(c),
            }
        }
        return Some(FlatVal::Str(out));
    }
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    let tok = rest[..end].trim();
    match tok {
        "true" => Some(FlatVal::Bool(true)),
        "false" => Some(FlatVal::Bool(false)),
        _ if tok.parse::<i64>().is_ok() => Some(FlatVal::Num(tok.to_string())),
        _ => None,
    }
}

/// Reads a top-level JSON field as a string, if it is one.
fn flat_str(text: &str, key: &str) -> Option<String> {
    match flat_field(text, key) {
        Some(FlatVal::Str(s)) => Some(s),
        _ => None,
    }
}

/// The fields a bundled PR record carries, parsed once for
/// both modes: the record's number, its state, and whether it
/// merged. None when the record does not parse or lacks any of
/// the three fields.
pub(crate) fn parse_pr_record(bytes: &[u8]) -> Option<(u64, String, bool)> {
    let text = String::from_utf8_lossy(bytes);
    let rec_num = match flat_field(&text, "number") {
        Some(FlatVal::Num(n)) => n.parse::<u64>().ok(),
        _ => None,
    }?;
    let state = flat_str(&text, "state")?;
    let merged = match flat_field(&text, "merged") {
        Some(FlatVal::Bool(b)) => Some(b),
        _ => None,
    }?;
    Some((rec_num, state, merged))
}

/// Checks a pull request claim against the bytes of `records/pr-N.json`.
fn check_pr_record(
    cited: &str,
    bytes: &[u8],
    number: u64,
    want_merged: bool,
) -> (Status, String, Option<RecordEvidence>) {
    let evidence = Some(record_evidence(cited, bytes, &PR_RECORD_KEYS));
    let (status, detail) = match parse_pr_record(bytes) {
        Some((n, state, merged)) => {
            if n != number {
                (
                    Status::Unverifiable,
                    format!("bundled record describes PR {n}, not PR {number}"),
                )
            } else {
                let holds = if want_merged {
                    state == "closed" && merged
                } else {
                    state == "open"
                };
                if holds {
                    (
                        Status::Ok,
                        format!(
                            "record shows the pull request {}",
                            if want_merged { "merged" } else { "open" }
                        ),
                    )
                } else {
                    (
                        Status::Contradicted,
                        format!("record shows state {state}, merged {merged}"),
                    )
                }
            }
        }
        _ => (
            Status::Unverifiable,
            "bundled record lacks the fields this claim needs".to_string(),
        ),
    };
    (status, detail, evidence)
}

/// Checks a CI claim against the bytes of `records/ci-SHA.json`.
fn check_ci_record(
    cited: &str,
    bytes: &[u8],
    sha: &str,
    want: &str,
) -> (Status, String, Option<RecordEvidence>) {
    let evidence = Some(record_evidence(cited, bytes, &CI_RECORD_KEYS));
    let text = String::from_utf8_lossy(bytes);
    let head = flat_str(&text, "head_sha");
    let status = flat_str(&text, "status");
    let conclusion = flat_str(&text, "conclusion");
    let (status, detail) = match (head, status, conclusion) {
        (Some(head), Some(status), Some(conclusion)) => {
            if !head.to_lowercase().starts_with(&sha.to_lowercase()) {
                (
                    Status::Unverifiable,
                    "bundled record describes a different head".to_string(),
                )
            } else if status != "completed" {
                (
                    Status::Unverifiable,
                    "the recorded run has not completed".to_string(),
                )
            } else if conclusion == want {
                (Status::Ok, format!("record shows the run {conclusion}"))
            } else {
                (
                    Status::Contradicted,
                    format!("record shows the run {conclusion}"),
                )
            }
        }
        _ => (
            Status::Unverifiable,
            "bundled record lacks the fields this claim needs".to_string(),
        ),
    };
    (status, detail, evidence)
}

/// Check a record-backed claim against the record the
/// bundle carries, building the evidence entry from the same
/// bytes the verdict rests on: one read, both outcomes.
fn check_record_claim(
    spec: &Spec,
    claim_prose: &str,
    bundle: &dyn BundleSource,
) -> (Status, String, Option<RecordEvidence>) {
    match spec {
        Spec::PrState {
            number,
            want_merged,
        } => {
            let cited = format!("records/pr-{number}.json");
            match read_cited_source(bundle, &cited) {
                Ok(bytes) => check_pr_record(&cited, &bytes, *number, *want_merged),
                Err(e) => (e.0, e.1, None),
            }
        }
        Spec::CiState { sha, want } => {
            let cited = format!("records/ci-{sha}.json");
            match read_cited_source(bundle, &cited) {
                Ok(bytes) => check_ci_record(&cited, &bytes, sha, want),
                Err(e) => (e.0, e.1, None),
            }
        }
        Spec::AnnealVerdict { name, want } => {
            let cited = format!("records/anneal-{name}.json");
            match read_cited_source(bundle, &cited) {
                Ok(bytes) => anneal::check_anneal_receipt(
                    &cited,
                    &bytes,
                    claim_prose,
                    anneal::AnnealCheck::Verdict(*want),
                ),
                Err(e) => (e.0, e.1, None),
            }
        }
        Spec::AnnealAssumptions { name, want } => {
            let cited = format!("records/anneal-{name}.json");
            match read_cited_source(bundle, &cited) {
                Ok(bytes) => anneal::check_anneal_receipt(
                    &cited,
                    &bytes,
                    claim_prose,
                    anneal::AnnealCheck::Assumptions(*want),
                ),
                Err(e) => (e.0, e.1, None),
            }
        }
        Spec::AnnealSandbox { name, want } => {
            let cited = format!("records/anneal-{name}.json");
            match read_cited_source(bundle, &cited) {
                Ok(bytes) => anneal::check_anneal_receipt(
                    &cited,
                    &bytes,
                    claim_prose,
                    anneal::AnnealCheck::Sandbox(want),
                ),
                Err(e) => (e.0, e.1, None),
            }
        }
        Spec::AnnealInputSha256 { name, path, want } => {
            let cited = format!("records/anneal-{name}.json");
            match read_cited_source(bundle, &cited) {
                Ok(bytes) => anneal::check_anneal_receipt(
                    &cited,
                    &bytes,
                    claim_prose,
                    anneal::AnnealCheck::InputSha256 { path, want },
                ),
                Err(e) => (e.0, e.1, None),
            }
        }
        _ => (
            Status::Malformed,
            "internal error: not a record-backed claim".to_string(),
            None,
        ),
    }
}

/// Checks one already-parsed [`Spec`] against the bundle and optional
/// repository.
fn check(
    spec: &Spec,
    claim_prose: &str,
    bundle: &dyn BundleSource,
    repo: Option<&dyn RepoFacts>,
) -> (Status, String, Option<RecordEvidence>) {
    let (status, detail) = match spec {
        Spec::Exists { path } => match bundle.file_exists(path) {
            Ok(true) => (Status::Ok, "exists".to_string()),
            Ok(false) => (Status::Unverifiable, "cited file missing".to_string()),
            Err(e) => e.into_verdict(),
        },
        Spec::Size { path, want } => match read_cited_source(bundle, path) {
            Ok(bytes) => {
                let actual = bytes.len() as u64;
                if actual == *want {
                    (Status::Ok, format!("size {actual}"))
                } else {
                    (
                        Status::Contradicted,
                        format!("report says {want} bytes, bundle says {actual}"),
                    )
                }
            }
            Err(e) => e,
        },
        Spec::Sha256 { path, want } => match read_cited_source(bundle, path) {
            Ok(bytes) => {
                let actual = sha256::sha256_hex(&bytes);
                if actual == *want {
                    (Status::Ok, "sha256 matches".to_string())
                } else {
                    (
                        Status::Contradicted,
                        format!(
                            "report says {}..., bundle says {}...",
                            &want[..12],
                            &actual[..12]
                        ),
                    )
                }
            }
            Err(e) => e,
        },
        Spec::Quote { span, path } => match read_cited_source(bundle, path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                if text.contains(span.as_str()) {
                    (Status::Ok, "span found verbatim".to_string())
                } else {
                    (
                        Status::Contradicted,
                        "quoted span not found verbatim in cited file".to_string(),
                    )
                }
            }
            Err(e) => e,
        },
        Spec::Count {
            pattern,
            path,
            want,
        } => match read_cited_source(bundle, path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let actual = if let Some(prefix) = pattern.strip_prefix('^') {
                    text.lines().filter(|l| l.starts_with(prefix)).count() as u64
                } else {
                    text.lines()
                        .filter(|l| l.contains(pattern.as_str()))
                        .count() as u64
                };
                if actual == *want {
                    (Status::Ok, format!("count {actual}"))
                } else {
                    (
                        Status::Contradicted,
                        format!("report says {want}, recomputed {actual}"),
                    )
                }
            }
            Err(e) => e,
        },
        Spec::RunFact { fact, path, want } => match read_cited_source(bundle, path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                match last_tally(&text, *fact) {
                    Some(actual) if actual == *want => {
                        (Status::Ok, format!("{} recorded as {actual}", fact.word()))
                    }
                    Some(actual) => (
                        Status::Contradicted,
                        format!(
                            "report says {} {}, cited log records {actual}",
                            want,
                            fact.word()
                        ),
                    ),
                    None => (
                        Status::Unverifiable,
                        format!("cited log records no {} tally", fact.word()),
                    ),
                }
            }
            Err(e) => e,
        },
        Spec::PrState { .. }
        | Spec::CiState { .. }
        | Spec::AnnealVerdict { .. }
        | Spec::AnnealAssumptions { .. }
        | Spec::AnnealSandbox { .. }
        | Spec::AnnealInputSha256 { .. } => {
            return check_record_claim(spec, claim_prose, bundle);
        }
        Spec::Commit { .. }
        | Spec::Ancestor { .. }
        | Spec::DiffFiles { .. }
        | Spec::DiffTouches { .. } => check_git(spec, repo),
    };
    (status, detail, None)
}

/// Verify every claim in `report` against the bundle at `bundle`,
/// with no repository: git claims come out unverifiable. Claim
/// lines are lines beginning with `- CLAIM:`. A claim line without
/// a parseable evidence marker is malformed, never skipped.
pub fn verify_report(report: &str, bundle: &Path) -> Verdict {
    verify_report_repo(report, bundle, None)
}

/// Verify every claim in `report` against the bundle at `bundle`,
/// with git claims checked against `repo` when the bundle carries
/// one.
pub fn verify_report_repo(report: &str, bundle: &Path, repo: Option<&dyn RepoFacts>) -> Verdict {
    let fs_bundle = FsBundle::new(bundle);
    verify_report_source(report, &fs_bundle, repo)
}

/// Verify every claim in `report` against any [`BundleSource`] (disk or
/// in-memory) and optional [`RepoFacts`].
pub fn verify_report_source(
    report: &str,
    bundle: &dyn BundleSource,
    repo: Option<&dyn RepoFacts>,
) -> Verdict {
    let mut results = Vec::new();
    for (idx, line) in report.lines().enumerate() {
        if !line.starts_with("- CLAIM:") {
            continue;
        }
        let line_no = idx + 1;
        let parsed = line.rfind("[evidence:").and_then(|start| {
            line[start..]
                .strip_prefix("[evidence:")
                .and_then(|s| s.strip_suffix(']'))
                .map(|spec_text| (line["- CLAIM:".len()..start].trim(), spec_text))
        });
        let result = match parsed {
            None => ClaimResult {
                line: line_no,
                status: Status::Malformed,
                detail: "claim carries no evidence marker".to_string(),
                spec: None,
                evidence: None,
            },
            Some((claim_prose, spec_text)) => match parse_spec(spec_text) {
                Ok(spec) => {
                    let (status, detail, evidence) = check(&spec, claim_prose, bundle, repo);
                    ClaimResult {
                        line: line_no,
                        status,
                        detail,
                        spec: Some(spec_text.trim().to_string()),
                        evidence,
                    }
                }
                Err(e) => ClaimResult {
                    line: line_no,
                    status: Status::Malformed,
                    detail: e,
                    spec: Some(spec_text.trim().to_string()),
                    evidence: None,
                },
            },
        };
        results.push(result);
    }
    Verdict { results }
}

/// A tiny stand-in for a tempdir so the core test suite needs no
/// external crate, shared by every test module in the crate.
/// Directories are created under the system temp dir with a
/// process-unique suffix and removed on drop.
#[cfg(test)]
pub(crate) mod testdir {
    use std::path::PathBuf;

    pub struct Dir(PathBuf);

    impl Dir {
        pub fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let mut p = std::env::temp_dir();
            p.push(format!("paperproof-core-test-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Dir(p)
        }

        pub fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn bundle_with(files: &[(&str, &[u8])]) -> crate::testdir::Dir {
        let dir = crate::testdir::Dir::new();
        for (name, bytes) in files {
            let path = dir.path().join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            let mut f = std::fs::File::create(&path).unwrap();
            f.write_all(bytes).unwrap();
        }
        dir
    }

    #[test]
    fn honest_claims_all_verify() {
        let dir = bundle_with(&[("doc.md", b"# Title\n\nbody text here\n")]);
        let report = "- CLAIM: it exists [evidence: exists doc.md]\n\
                      - CLAIM: size [evidence: size doc.md == 24]\n\
                      - CLAIM: quote [evidence: quote \"body text\" in doc.md]\n\
                      - CLAIM: count [evidence: count \"^# \" in doc.md == 1]\n";
        let verdict = verify_report(report, dir.path());
        assert_eq!(verdict.exit_code(), 0, "results: {:?}", verdict.results);
        assert_eq!(verdict.claims_checked(), 4);
    }

    #[test]
    fn wrong_size_is_contradicted() {
        let dir = bundle_with(&[("doc.md", b"abc")]);
        let report = "- CLAIM: size [evidence: size doc.md == 99]\n";
        let verdict = verify_report(report, dir.path());
        assert_eq!(verdict.exit_code(), 1);
        assert_eq!(verdict.results[0].status, Status::Contradicted);
    }

    #[test]
    fn missing_file_is_unverifiable() {
        let dir = bundle_with(&[]);
        let report = "- CLAIM: size [evidence: size gone.md == 3]\n";
        let verdict = verify_report(report, dir.path());
        assert_eq!(verdict.exit_code(), 3);
    }

    #[test]
    fn uncited_claim_is_malformed() {
        let dir = bundle_with(&[]);
        let report = "- CLAIM: the gate ran 205 tests\n";
        let verdict = verify_report(report, dir.path());
        assert_eq!(verdict.exit_code(), 2);
    }

    #[test]
    fn escaping_path_is_malformed() {
        let dir = bundle_with(&[]);
        let report = "- CLAIM: x [evidence: exists ../outside.md]\n";
        let verdict = verify_report(report, dir.path());
        assert_eq!(verdict.results[0].status, Status::Malformed);
    }

    #[test]
    fn contradicted_outranks_unverifiable() {
        let dir = bundle_with(&[("doc.md", b"abc")]);
        let report = "- CLAIM: a [evidence: size gone.md == 1]\n\
                      - CLAIM: b [evidence: size doc.md == 99]\n";
        let verdict = verify_report(report, dir.path());
        assert_eq!(verdict.exit_code(), 1);
    }

    // A synthetic commit graph for the git claim classes:
    // 1111111a <- 2222222b <- 3333333c, and 1111111a <- 4444444d.
    struct StubRepo;

    impl StubRepo {
        fn resolve(&self, sha: &str) -> Option<String> {
            let keys = ["1111111a", "2222222b", "3333333c", "4444444d"];
            let found: Vec<&&str> = keys.iter().filter(|k| k.starts_with(sha)).collect();
            if found.len() == 1 {
                Some(found[0].to_string())
            } else {
                None
            }
        }
    }

    impl RepoFacts for StubRepo {
        fn resolves_to_commit(&self, sha: &str) -> Tri {
            if self.resolve(sha).is_some() {
                Tri::Yes
            } else {
                Tri::No
            }
        }

        fn is_ancestor(&self, anc: &str, desc: &str) -> Tri {
            let parents: std::collections::HashMap<&str, Vec<&str>> =
                std::collections::HashMap::from([
                    ("1111111a", vec![]),
                    ("2222222b", vec!["1111111a"]),
                    ("3333333c", vec!["2222222b"]),
                    ("4444444d", vec!["1111111a"]),
                ]);
            let (Some(anc), Some(desc)) = (self.resolve(anc), self.resolve(desc)) else {
                return Tri::Unknown;
            };
            let mut stack = vec![desc];
            let mut seen = std::collections::HashSet::new();
            while let Some(cur) = stack.pop() {
                if cur == anc {
                    return Tri::Yes;
                }
                if seen.insert(cur.clone())
                    && let Some(ps) = parents.get(cur.as_str())
                {
                    stack.extend(ps.iter().map(|p| p.to_string()));
                }
            }
            Tri::No
        }

        fn diff_files(&self, a: &str, b: &str) -> Option<Vec<String>> {
            let (Some(a), Some(b)) = (self.resolve(a), self.resolve(b)) else {
                return None;
            };
            if a == "1111111a" && b == "3333333c" {
                Some(vec!["src/lib.rs".to_string(), "README.md".to_string()])
            } else {
                Some(Vec::new())
            }
        }
    }

    fn git_verdict(report: &str) -> Verdict {
        let dir = bundle_with(&[]);
        verify_report_repo(report, dir.path(), Some(&StubRepo))
    }

    #[test]
    fn commit_claim_resolves_full_and_short() {
        let v = git_verdict("- CLAIM: landed [evidence: commit 3333333c]\n");
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = git_verdict("- CLAIM: landed [evidence: commit 3333333]\n");
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
    }

    #[test]
    fn commit_claim_missing_is_unverifiable() {
        let v = git_verdict("- CLAIM: landed [evidence: commit 9999999e]\n");
        assert_eq!(v.exit_code(), 3);
        assert_eq!(v.results[0].status, Status::Unverifiable);
    }

    #[test]
    fn git_claim_without_repo_is_unverifiable() {
        let dir = bundle_with(&[]);
        let v = verify_report("- CLAIM: landed [evidence: commit 3333333c]\n", dir.path());
        assert_eq!(v.exit_code(), 3);
    }

    #[test]
    fn ancestry_holds_and_fails() {
        let v = git_verdict("- CLAIM: based [evidence: ancestor 1111111a of 3333333c]\n");
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = git_verdict("- CLAIM: based [evidence: ancestor 3333333c of 1111111a]\n");
        assert_eq!(v.exit_code(), 1);
        assert_eq!(v.results[0].status, Status::Contradicted);
        let v = git_verdict("- CLAIM: based [evidence: ancestor 4444444d of 3333333c]\n");
        assert_eq!(v.exit_code(), 1);
    }

    #[test]
    fn diff_scope_count_and_touches() {
        let v = git_verdict("- CLAIM: scope [evidence: diff 1111111a..3333333c files == 2]\n");
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = git_verdict("- CLAIM: scope [evidence: diff 1111111a..3333333c files == 5]\n");
        assert_eq!(v.exit_code(), 1);
        let v =
            git_verdict("- CLAIM: scope [evidence: diff 1111111a..3333333c touches README.md]\n");
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = git_verdict(
            "- CLAIM: scope [evidence: diff 1111111a..3333333c touches src/other.rs]\n",
        );
        assert_eq!(v.exit_code(), 1);
        assert_eq!(v.results[0].status, Status::Contradicted);
    }

    #[test]
    fn malformed_git_markers_are_malformed() {
        let v = git_verdict("- CLAIM: x [evidence: commit not-hex!]\n");
        assert_eq!(v.results[0].status, Status::Malformed);
        let v = git_verdict("- CLAIM: x [evidence: diff 1111111a..3333333c touches ../escape]\n");
        assert_eq!(v.results[0].status, Status::Malformed);
        let v = git_verdict("- CLAIM: x [evidence: ancestor 1111111a 3333333c]\n");
        assert_eq!(v.results[0].status, Status::Malformed);
    }

    const RUN_LOG: &[u8] = b"running 15 tests\n\
                             test result: ok. 15 passed; 0 failed; 0 skipped\n\
                             process finished, exit code 0\n";

    #[test]
    fn run_facts_verify_against_the_cited_log() {
        let dir = bundle_with(&[("gate.log", RUN_LOG)]);
        let report = "- CLAIM: suite [evidence: run passed in gate.log == 15]\n\
                      - CLAIM: suite [evidence: run failed in gate.log == 0]\n\
                      - CLAIM: suite [evidence: run skipped in gate.log == 0]\n\
                      - CLAIM: suite [evidence: run exit in gate.log == 0]\n";
        let v = verify_report(report, dir.path());
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        assert_eq!(v.claims_checked(), 4);
    }

    #[test]
    fn run_fact_that_disagrees_is_contradicted() {
        let dir = bundle_with(&[("gate.log", RUN_LOG)]);
        let v = verify_report(
            "- CLAIM: suite [evidence: run passed in gate.log == 16]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 1);
        assert_eq!(v.results[0].status, Status::Contradicted);
    }

    #[test]
    fn run_fact_the_log_does_not_record_is_unverifiable() {
        let dir = bundle_with(&[("gate.log", b"15 passed and nothing else\n")]);
        let v = verify_report(
            "- CLAIM: suite [evidence: run failed in gate.log == 0]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
        assert_eq!(v.results[0].status, Status::Unverifiable);
        let v = verify_report(
            "- CLAIM: suite [evidence: run passed in gone.log == 15]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
    }

    #[test]
    fn pr_result_carries_the_record_evidence() {
        let record = b"{\"number\":452,\"state\":\"closed\",\"merged\":true}";
        let dir = bundle_with(&[("records/pr-452.json", record)]);
        let v = verify_report(
            "- CLAIM: the change landed [evidence: pr 452 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.results[0].status, Status::Ok);
        assert_eq!(v.results[0].spec.as_deref(), Some("pr 452 state == merged"));
        let ev = v.results[0].evidence.as_ref().expect("record evidence");
        assert_eq!(ev.path, "records/pr-452.json");
        assert_eq!(ev.sha256, sha256::sha256_hex(record));
        assert_eq!(
            ev.fields,
            vec![
                (
                    "number".to_string(),
                    EvidenceValue::Number("452".to_string())
                ),
                (
                    "state".to_string(),
                    EvidenceValue::Text("closed".to_string())
                ),
                ("merged".to_string(), EvidenceValue::Bool(true)),
            ]
        );
    }

    #[test]
    fn ci_result_carries_the_record_evidence() {
        let record =
            b"{\"head_sha\":\"abc1234ffff\",\"status\":\"completed\",\"conclusion\":\"success\"}";
        let dir = bundle_with(&[("records/ci-abc1234.json", record)]);
        let v = verify_report(
            "- CLAIM: the gate ran [evidence: ci abc1234 state == success]\n",
            dir.path(),
        );
        assert_eq!(v.results[0].status, Status::Ok);
        let ev = v.results[0].evidence.as_ref().expect("record evidence");
        assert_eq!(ev.path, "records/ci-abc1234.json");
        assert_eq!(ev.sha256, sha256::sha256_hex(record));
        assert_eq!(
            ev.fields,
            vec![
                (
                    "head_sha".to_string(),
                    EvidenceValue::Text("abc1234ffff".to_string())
                ),
                (
                    "status".to_string(),
                    EvidenceValue::Text("completed".to_string())
                ),
                (
                    "conclusion".to_string(),
                    EvidenceValue::Text("success".to_string())
                ),
            ]
        );
    }

    #[test]
    fn evidence_numbers_render_in_canonical_form() {
        // The flat reader accepts tokens JSON would not print;
        // the evidence entry carries the canonical number, so
        // an export stays valid JSON.
        let record = b"{\"number\":0452,\"state\":\"closed\",\"merged\":true}";
        let dir = bundle_with(&[("records/pr-452.json", record)]);
        let v = verify_report(
            "- CLAIM: the change landed [evidence: pr 452 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.results[0].status, Status::Ok);
        let ev = v.results[0].evidence.as_ref().expect("record evidence");
        assert_eq!(
            ev.fields[0],
            (
                "number".to_string(),
                EvidenceValue::Number("452".to_string())
            )
        );
    }

    #[test]
    fn missing_record_and_missing_marker_carry_no_evidence() {
        let dir = bundle_with(&[]);
        let v = verify_report(
            "- CLAIM: the change landed [evidence: pr 452 state == merged]\n\
             - CLAIM: a claim with no marker at all\n",
            dir.path(),
        );
        assert_eq!(v.results[0].status, Status::Unverifiable);
        assert!(v.results[0].evidence.is_none());
        assert_eq!(v.results[1].status, Status::Malformed);
        assert!(v.results[1].spec.is_none());
        assert!(v.results[1].evidence.is_none());
    }

    #[test]
    fn last_tally_in_the_log_is_the_record() {
        let log = b"first attempt: 10 passed; 5 failed\n\
                    second attempt: 15 passed; 0 failed\n";
        let dir = bundle_with(&[("gate.log", log)]);
        let v = verify_report(
            "- CLAIM: suite [evidence: run passed in gate.log == 15]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = verify_report(
            "- CLAIM: suite [evidence: run passed in gate.log == 10]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 1);
    }

    const PR_MERGED: &[u8] =
        br#"{"number": 568, "state": "closed", "merged": true, "title": "Publish the study"}"#;
    const PR_OPEN: &[u8] = br#"{"number": 12, "state": "open", "merged": false}"#;
    const CI_DONE: &[u8] = br#"{"head_sha": "2bb685b82cf8f723c57cfdd2da6946460e50fbfa", "status": "completed", "conclusion": "success"}"#;

    #[test]
    fn pr_state_checks_against_the_bundled_record() {
        let dir = bundle_with(&[
            ("records/pr-568.json", PR_MERGED),
            ("records/pr-12.json", PR_OPEN),
        ]);
        let v = verify_report(
            "- CLAIM: landed [evidence: pr 568 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = verify_report(
            "- CLAIM: pending [evidence: pr 12 state == open]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = verify_report(
            "- CLAIM: landed [evidence: pr 12 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 1);
        assert_eq!(v.results[0].status, Status::Contradicted);
        let v = verify_report(
            "- CLAIM: landed [evidence: pr 568 state == open]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 1);
    }

    #[test]
    fn pr_claim_without_a_record_is_unverifiable() {
        let dir = bundle_with(&[]);
        let v = verify_report(
            "- CLAIM: landed [evidence: pr 568 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
        // A record whose number names a different pull request
        // does not cover the claim.
        let dir = bundle_with(&[("records/pr-568.json", PR_OPEN)]);
        let v = verify_report(
            "- CLAIM: landed [evidence: pr 568 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
        assert_eq!(v.results[0].status, Status::Unverifiable);
    }

    #[test]
    fn unusable_record_leaves_the_claim_unverifiable() {
        let dir = bundle_with(&[("records/pr-568.json", b"not a record at all")]);
        let v = verify_report(
            "- CLAIM: landed [evidence: pr 568 state == merged]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
        assert_eq!(v.results[0].status, Status::Unverifiable);
    }

    #[test]
    fn ci_state_checks_against_the_bundled_record() {
        let dir = bundle_with(&[("records/ci-2bb685b8.json", CI_DONE)]);
        let v = verify_report(
            "- CLAIM: gate [evidence: ci 2bb685b8 state == success]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 0, "results: {:?}", v.results);
        let v = verify_report(
            "- CLAIM: gate [evidence: ci 2bb685b8 state == failure]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 1);
        // A record whose head does not match the claimed head does
        // not cover the claim, even filed under the claimed name.
        let dir = bundle_with(&[("records/ci-1111111a.json", CI_DONE)]);
        let v = verify_report(
            "- CLAIM: gate [evidence: ci 1111111a state == success]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
    }

    #[test]
    fn ci_claim_for_an_unfinished_run_is_unverifiable() {
        let rec = br#"{"head_sha": "2bb685b8", "status": "in_progress", "conclusion": null}"#;
        let dir = bundle_with(&[("records/ci-2bb685b8.json", rec)]);
        let v = verify_report(
            "- CLAIM: gate [evidence: ci 2bb685b8 state == success]\n",
            dir.path(),
        );
        assert_eq!(v.exit_code(), 3);
        assert_eq!(v.results[0].status, Status::Unverifiable);
    }

    #[test]
    fn memory_bundle_and_repo_verify_without_filesystem() {
        let bundle = MemoryBundle::from_files([
            ("notes.txt", b"- build\n- test\n".as_slice()),
            (
                "records/pr-41.json",
                br#"{"number": 41, "state": "closed", "merged": true}"#.as_slice(),
            ),
        ])
        .unwrap();
        let mut repo = MemoryRepo::new();
        repo.commits.insert("1111111a".to_string());
        repo.commits.insert("2222222b".to_string());
        repo.parents
            .insert("2222222b".to_string(), vec!["1111111a".to_string()]);
        repo.diffs.insert(
            ("1111111a".to_string(), "2222222b".to_string()),
            vec!["src/lib.rs".to_string()],
        );
        let report = "\
- CLAIM: notes [evidence: count \"^- \" in notes.txt == 2]
- CLAIM: pr [evidence: pr 41 state == merged]
- CLAIM: anc [evidence: ancestor 1111111a of 2222222b]
- CLAIM: diff [evidence: diff 1111111a..2222222b touches src/lib.rs]
- CLAIM: win-escape [evidence: exists ..\\outside.txt]
- CLAIM: drive-escape [evidence: exists C:\\secret.txt]
";
        let v = verify_report_source(report, &bundle, Some(&repo));
        assert_eq!(v.results[0].status, Status::Ok);
        assert_eq!(v.results[1].status, Status::Ok);
        assert_eq!(v.results[2].status, Status::Ok);
        assert_eq!(v.results[3].status, Status::Ok);
        assert_eq!(v.results[4].status, Status::Malformed);
        assert_eq!(v.results[5].status, Status::Malformed);
    }
}
