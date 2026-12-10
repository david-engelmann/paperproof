//! The paperproof command line.
//!
//! Usage: paperproof verify REPORT --bundle DIR [--format FMT] [--json] [--attest] [--attest-dsse]
//!        paperproof extract REPORT --bundle DIR [--format FMT] [--json] [--attest] [--attest-dsse]
//!        paperproof inspect --bundle DIR [--json]
//!        paperproof doctor --bundle DIR [--json]
//!        paperproof completions <bash|zsh|fish|powershell>
//!        paperproof mcp
//!        paperproof mcp-config [--client claude|codex|cursor|generic]
//!
//! Exit codes follow DECISIONS.md D5: 0 verified, 1 contradicted, 2 malformed,
//! 3 unverifiable, 64 usage, 66 input unreadable.

mod json;
mod mcp;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use paperproof_core::attest::{
    EXTRACT_LINE, LIMIT_LINE, Statement, build_statement, extract_stmt_claims, json_escape,
    render_attestation, status_counts, verify_stmt_claims,
};
use paperproof_core::extract::{Extraction, Trust, verify_extracted};
use paperproof_core::sha256::sha256_hex;
use paperproof_core::{
    BundleSource, FsBundle, RepoFacts, Status, Tri, Verdict, verify_report_repo,
};

use json::Json;

/// Output rendering format for `verify` and `extract`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Text,
    Json,
    Markdown,
    Sarif,
    Github,
}

impl OutputFormat {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "text" => Some(Self::Text),
            "json" => Some(Self::Json),
            "markdown" | "md" => Some(Self::Markdown),
            "sarif" => Some(Self::Sarif),
            "github" => Some(Self::Github),
            _ => None,
        }
    }
}

/// RepoFacts supplied by the auditor's git, run against the
/// repository bundled at `dir`.
pub(crate) struct GitRepo {
    /// Path to the bundled repository directory.
    pub(crate) dir: PathBuf,
}

impl GitRepo {
    /// The repository's HEAD commit, for the attestation's
    /// bundle pin; None when it cannot be read.
    pub(crate) fn head(&self) -> Option<String> {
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
    fn resolves_to_commit(&self, sha: &str) -> Tri {
        let spec = format!("{sha}^{{commit}}");
        match self.run(&["rev-parse", "--verify", "--quiet", &spec]) {
            Some((0, _)) => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Unknown,
        }
    }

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

    fn diff_files(&self, a: &str, b: &str) -> Option<Vec<String>> {
        let (code, out) = self.run(&["diff", "--name-only", a, b])?;
        if code != 0 {
            return None;
        }
        Some(
            out.lines()
                .filter(|l| !l.is_empty())
                .map(|l| l.replace('\\', "/"))
                .collect(),
        )
    }
}

/// Opens the bundled repository under `bundle_dir/repo` if present.
pub(crate) fn open_git_repo(bundle_dir: &Path) -> Option<GitRepo> {
    let repo_dir = bundle_dir.join("repo");
    if repo_dir.is_dir() && (repo_dir.join(".git").exists() || repo_dir.join("HEAD").exists()) {
        Some(GitRepo { dir: repo_dir })
    } else {
        None
    }
}

fn help_text() -> &'static str {
    "\
paperproof - deterministic verifier for agent work reports

USAGE:
    paperproof verify REPORT --bundle DIR [--format text|json|markdown|sarif|github] [--json] [--attest] [--attest-dsse]
    paperproof extract REPORT --bundle DIR [--format text|json|markdown|sarif|github] [--json] [--attest] [--attest-dsse]
    paperproof inspect --bundle DIR [--json]
    paperproof doctor --bundle DIR [--json]
    paperproof completions <bash|zsh|fish|powershell>
    paperproof mcp
    paperproof mcp-config [--client claude|codex|cursor|generic]
    paperproof --version | --help

EXIT CODES:
    0   Every checkable claim verified
    1   At least one claim is contradicted by evidence
    2   Malformed claim line, marker, or escaping bundle path
    3   Unverifiable (required evidence missing from bundle)
    64  Invalid command line usage
    66  Input report or bundle unreadable"
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: paperproof verify REPORT --bundle DIR [--format FMT] [--json] [--attest] [--attest-dsse]"
    );
    eprintln!(
        "       paperproof extract REPORT --bundle DIR [--format FMT] [--json] [--attest] [--attest-dsse]"
    );
    eprintln!("       paperproof inspect --bundle DIR [--json]");
    eprintln!("       paperproof doctor --bundle DIR [--json]");
    eprintln!("       paperproof completions <bash|zsh|fish|powershell>");
    eprintln!("       paperproof mcp | mcp-config [--client claude|codex|cursor|generic]");
    ExitCode::from(64)
}

/// One verdict row for output. The extract mode's rows carry
/// a class and a trust standing; the verify mode's do not.
struct Row<'a> {
    line: usize,
    class: Option<&'a str>,
    trust: Option<&'a str>,
    status: Status,
    detail: &'a str,
}

fn render_rows_json(rows: &[Row], count_key: &str, count: usize, exit: i32) -> String {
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
    out
}

/// Formats a [`Verdict`] as deterministic JSON for CLI `--json` and MCP.
pub(crate) fn format_verify_json(verdict: &Verdict) -> String {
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
    render_rows_json(
        &rows,
        "claims_checked",
        verdict.claims_checked(),
        verdict.exit_code(),
    )
}

/// Formats an [`Extraction`] as deterministic JSON for CLI `--json` and MCP.
pub(crate) fn format_extract_json(extraction: &Extraction) -> String {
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
    render_rows_json(
        &rows,
        "claims_extracted",
        extraction.claims_extracted(),
        extraction.exit_code(),
    )
}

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

fn print_markdown(rows: &[Row], mode: &str, report_path: &Path, exit: i32, extract_mode: bool) {
    let verdict_label = match exit {
        0 => "VERIFIED (exit 0)",
        1 => "CONTRADICTED (exit 1)",
        2 => "MALFORMED (exit 2)",
        3 => "UNVERIFIABLE (exit 3)",
        _ => "FAILED",
    };
    println!(
        "### paperproof {mode}: `{}` - {verdict_label}\n",
        report_path.display()
    );
    if extract_mode {
        println!("| Line | Class | Trust | Status | Detail |");
        println!("| --- | --- | --- | --- | --- |");
        for r in rows {
            println!(
                "| {} | `{}` | {} | **{}** | {} |",
                r.line,
                r.class.unwrap_or("-"),
                r.trust.unwrap_or("-"),
                r.status.label(),
                r.detail.replace('|', "\\|")
            );
        }
        println!("\n> {EXTRACT_LINE}");
        println!("> {LIMIT_LINE}");
    } else {
        println!("| Line | Status | Detail |");
        println!("| --- | --- | --- |");
        for r in rows {
            println!(
                "| {} | **{}** | {} |",
                r.line,
                r.status.label(),
                r.detail.replace('|', "\\|")
            );
        }
        println!("\n> {LIMIT_LINE}");
    }
}

fn print_sarif(rows: &[Row], report_path: &Path, extract_mode: bool) {
    let uri = report_path.to_string_lossy().replace('\\', "/");
    let mut results = Vec::new();
    for r in rows {
        if r.status == Status::Ok {
            continue;
        }
        let is_provisional = extract_mode && r.trust == Some("provisional");
        let level = if is_provisional { "note" } else { "error" };
        let rule_id = match r.status {
            Status::Contradicted => "PP001",
            Status::Unverifiable => "PP002",
            Status::Malformed => "PP003",
            Status::Ok => "PP000",
        };
        let msg = match (r.class, r.trust) {
            (Some(c), Some(t)) => format!("[{c} {t}] {}: {}", r.status.label(), r.detail),
            _ => format!("{}: {}", r.status.label(), r.detail),
        };
        results.push(format!(
            "{{\"ruleId\":\"{rule_id}\",\"level\":\"{level}\",\"message\":{{\"text\":\"{}\"}},\"locations\":[{{\"physicalLocation\":{{\"artifactLocation\":{{\"uri\":\"{}\"}},\"region\":{{\"startLine\":{}}}}}}}]}}",
            json_escape(&msg),
            json_escape(&uri),
            r.line
        ));
    }
    let ver = env!("CARGO_PKG_VERSION");
    println!(
        "{{\"$schema\":\"https://raw.githubusercontent.com/oasis-tcs/sarif-spec/main/sarif-2.1/schema/sarif-schema-2.1.0.json\",\"version\":\"2.1.0\",\"runs\":[{{\"tool\":{{\"driver\":{{\"name\":\"paperproof\",\"version\":\"{ver}\",\"informationUri\":\"https://david-engelmann.github.io/paperproof/\",\"rules\":[{{\"id\":\"PP001\",\"name\":\"ContradictedClaim\",\"shortDescription\":{{\"text\":\"Evidence in the bundle contradicts the claim\"}}}},{{\"id\":\"PP002\",\"name\":\"UnverifiableClaim\",\"shortDescription\":{{\"text\":\"Required evidence is missing from the bundle\"}}}},{{\"id\":\"PP003\",\"name\":\"MalformedClaim\",\"shortDescription\":{{\"text\":\"Claim marker or path escapes bundle containment\"}}}}]}}}},\"results\":[{}]}}]}}",
        results.join(",")
    );
}

fn print_github(rows: &[Row], report_path: &Path, exit: i32, extract_mode: bool) {
    let file = report_path.to_string_lossy().replace('\\', "/");
    for r in rows {
        if r.status == Status::Ok {
            continue;
        }
        let kind = if extract_mode && r.trust == Some("provisional") {
            "notice"
        } else {
            "error"
        };
        println!(
            "::{kind} file={file},line={},title=paperproof {}::{}",
            r.line,
            r.status.label(),
            r.detail
        );
    }
    println!(
        "::notice title=paperproof summary::claims={}, exit={exit}; {LIMIT_LINE}",
        rows.len()
    );
}

struct BundleInventory {
    files: Vec<(String, usize, String)>,
    pr_records: Vec<String>,
    ci_records: Vec<String>,
    anneal_records: Vec<String>,
    has_manifest: bool,
    manifest_sha256: Option<String>,
    git_head: Option<String>,
}

fn gather_inventory(bundle_dir: &Path) -> BundleInventory {
    let fs = FsBundle::new(bundle_dir);
    let listed = fs.list_files();
    let mut files = Vec::new();
    let mut pr_records = Vec::new();
    let mut ci_records = Vec::new();
    let mut anneal_records = Vec::new();
    let mut manifest_sha256 = None;
    for rel in listed {
        if let Ok(bytes) = fs.read_file(&rel) {
            let hex = sha256_hex(&bytes);
            if rel == "manifest.json" {
                manifest_sha256 = Some(hex.clone());
            }
            if rel.starts_with("records/pr-") && rel.ends_with(".json") {
                pr_records.push(rel.clone());
            } else if rel.starts_with("records/ci-") && rel.ends_with(".json") {
                ci_records.push(rel.clone());
            } else if rel.starts_with("records/anneal-") && rel.ends_with(".json") {
                anneal_records.push(rel.clone());
            }
            files.push((rel, bytes.len(), hex));
        }
    }
    let has_manifest = manifest_sha256.is_some();
    let git_head = open_git_repo(bundle_dir).and_then(|g| g.head());
    BundleInventory {
        files,
        pr_records,
        ci_records,
        anneal_records,
        has_manifest,
        manifest_sha256,
        git_head,
    }
}

/// Renders `inspect` JSON output for CLI and MCP.
pub(crate) fn inspect_json(bundle_dir: &Path) -> String {
    let inv = gather_inventory(bundle_dir);
    let file_items: Vec<String> = inv
        .files
        .iter()
        .map(|(p, sz, h)| {
            format!(
                "{{\"path\":\"{}\",\"bytes\":{sz},\"sha256\":\"{h}\"}}",
                json_escape(p)
            )
        })
        .collect();
    let pr_items: Vec<String> = inv
        .pr_records
        .iter()
        .map(|p| format!("\"{}\"", json_escape(p)))
        .collect();
    let ci_items: Vec<String> = inv
        .ci_records
        .iter()
        .map(|p| format!("\"{}\"", json_escape(p)))
        .collect();
    let anneal_items: Vec<String> = inv
        .anneal_records
        .iter()
        .map(|p| format!("\"{}\"", json_escape(p)))
        .collect();
    let manifest = inv
        .manifest_sha256
        .as_deref()
        .map(|m| format!("\"{}\"", json_escape(m)))
        .unwrap_or_else(|| "null".to_string());
    let head = inv
        .git_head
        .as_deref()
        .map(|h| format!("\"{}\"", json_escape(h)))
        .unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"bundle\":\"{}\",\"file_count\":{},\"has_manifest\":{},\"manifest_sha256\":{manifest},\"git_head\":{head},\"pr_records\":[{}],\"ci_records\":[{}],\"anneal_records\":[{}],\"files\":[{}]}}",
        json_escape(&bundle_dir.display().to_string()),
        inv.files.len(),
        inv.has_manifest,
        pr_items.join(","),
        ci_items.join(","),
        anneal_items.join(","),
        file_items.join(",")
    )
}

fn run_inspect(args: &[String]) -> ExitCode {
    let mut bundle: Option<PathBuf> = None;
    let mut json_out = false;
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
            "--json" => json_out = true,
            _ => return usage(),
        }
        i += 1;
    }
    let Some(bundle_dir) = bundle else {
        return usage();
    };
    if !bundle_dir.is_dir() {
        eprintln!("bundle {} is not a directory", bundle_dir.display());
        return ExitCode::from(66);
    }
    if json_out {
        println!("{}", inspect_json(&bundle_dir));
    } else {
        let inv = gather_inventory(&bundle_dir);
        println!("bundle: {}", bundle_dir.display());
        println!("files: {}", inv.files.len());
        println!(
            "manifest: {}",
            inv.manifest_sha256.as_deref().unwrap_or("absent")
        );
        println!("git_head: {}", inv.git_head.as_deref().unwrap_or("absent"));
        for (p, sz, h) in &inv.files {
            println!("  {p} ({sz} bytes, sha256 {h})");
        }
    }
    ExitCode::from(0)
}

fn count_symlinks(root: &Path) -> usize {
    let mut count = 0;
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 32 {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                count += 1;
            } else if ft.is_dir() && entry.file_name().to_string_lossy() != ".git" {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    count
}

fn run_doctor(args: &[String]) -> ExitCode {
    let mut bundle: Option<PathBuf> = None;
    let mut json_out = false;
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
            "--json" => json_out = true,
            _ => return usage(),
        }
        i += 1;
    }
    let Some(bundle_dir) = bundle else {
        return usage();
    };
    if !bundle_dir.is_dir() {
        eprintln!("bundle {} is not a directory", bundle_dir.display());
        return ExitCode::from(66);
    }

    let inv = gather_inventory(&bundle_dir);
    let fs = FsBundle::new(&bundle_dir);
    let symlinks = count_symlinks(&bundle_dir);
    let git_available = Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    let mut issues: Vec<String> = Vec::new();
    if symlinks > 0 {
        issues.push(format!(
            "{symlinks} symlink(s) detected in bundle (skipped per INV-5)"
        ));
    }
    for pr in &inv.pr_records {
        let valid = fs
            .read_file(pr)
            .ok()
            .and_then(|b| {
                std::str::from_utf8(&b)
                    .ok()
                    .and_then(|s| Json::parse(s).ok())
            })
            .map(|j| {
                j.get("number").is_some() && j.get("state").is_some() && j.get("merged").is_some()
            })
            .unwrap_or(false);
        if !valid {
            issues.push(format!(
                "{pr} is malformed or missing D14 fields (number, state, merged)"
            ));
        }
    }
    for ci in &inv.ci_records {
        let valid = fs
            .read_file(ci)
            .ok()
            .and_then(|b| {
                std::str::from_utf8(&b)
                    .ok()
                    .and_then(|s| Json::parse(s).ok())
            })
            .map(|j| {
                j.get("head_sha").is_some()
                    && j.get("status").is_some()
                    && j.get("conclusion").is_some()
            })
            .unwrap_or(false);
        if !valid {
            issues.push(format!(
                "{ci} is malformed or missing D14 fields (head_sha, status, conclusion)"
            ));
        }
    }
    if let Some(repo) = open_git_repo(&bundle_dir)
        && repo.head().is_none()
    {
        issues.push("bundled repo/ exists but HEAD could not be resolved".to_string());
    }
    let healthy = issues.is_empty();
    if json_out {
        let issue_json: Vec<String> = issues
            .iter()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .collect();
        println!(
            "{{\"healthy\":{healthy},\"file_count\":{},\"symlinks_skipped\":{symlinks},\"has_manifest\":{},\"has_repo\":{},\"git_available\":{git_available},\"issues\":[{}]}}",
            inv.files.len(),
            inv.has_manifest,
            inv.git_head.is_some(),
            issue_json.join(",")
        );
    } else {
        println!("bundle: {}", bundle_dir.display());
        println!("files: {}", inv.files.len());
        println!("symlinks skipped: {symlinks}");
        println!(
            "manifest.json: {}",
            if inv.has_manifest {
                "present"
            } else {
                "absent"
            }
        );
        println!(
            "bundled repo HEAD: {}",
            inv.git_head.as_deref().unwrap_or("absent")
        );
        println!("git binary available: {git_available}");
        if healthy {
            println!("status: OK (no bundle hygiene issues found)");
        } else {
            for issue in &issues {
                println!("issue: {issue}");
            }
        }
    }
    ExitCode::from(if healthy { 0 } else { 1 })
}

fn run_completions(args: &[String]) -> ExitCode {
    if args.len() != 2 {
        return usage();
    }
    match args[1].as_str() {
        "bash" => print!(
            "_paperproof() {{\n    local cur=\"${{COMP_WORDS[COMP_CWORD]}}\"\n    if [[ $COMP_CWORD -eq 1 ]]; then\n        COMPREPLY=( $(compgen -W \"verify extract inspect doctor completions mcp mcp-config help version\" -- \"$cur\") )\n    else\n        COMPREPLY=( $(compgen -W \"--bundle --format --json --attest --attest-dsse --client --help --version\" -- \"$cur\") )\n    fi\n}}\ncomplete -F _paperproof paperproof\n"
        ),
        "zsh" => print!(
            "#compdef paperproof\n_paperproof() {{\n  local -a cmds\n  cmds=(\n    'verify:Verify a marked work report'\n    'extract:Audit an unmarked prose report'\n    'inspect:Inspect an evidence bundle'\n    'doctor:Check bundle hygiene and D14 records'\n    'completions:Generate shell completions'\n    'mcp:Run read-only stdio MCP server'\n    'mcp-config:Print MCP client configuration'\n  )\n  _describe 'command' cmds\n}}\ncompdef _paperproof paperproof\n"
        ),
        "fish" => print!(
            "complete -c paperproof -f\ncomplete -c paperproof -n __fish_use_subcommand -a 'verify extract inspect doctor completions mcp mcp-config help version'\ncomplete -c paperproof -l bundle -r\ncomplete -c paperproof -l format -xa 'text json markdown sarif github'\ncomplete -c paperproof -l json\ncomplete -c paperproof -l attest\ncomplete -c paperproof -l attest-dsse\n"
        ),
        "powershell" => print!(
            "Register-ArgumentCompleter -Native -CommandName paperproof -ScriptBlock {{\n    param($wordToComplete, $commandAst, $cursorPosition)\n    @('verify','extract','inspect','doctor','completions','mcp','mcp-config','help','version') | Where-Object {{ $_ -like \"$wordToComplete*\" }}\n}}\n"
        ),
        _ => return usage(),
    }
    ExitCode::from(0)
}

fn run_mcp_config(args: &[String]) -> ExitCode {
    let mut client = "generic";
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--client" => {
                i += 1;
                if i >= args.len() {
                    return usage();
                }
                client = args[i].as_str();
            }
            _ => return usage(),
        }
        i += 1;
    }
    if mcp::print_mcp_config(client).is_err() {
        return usage();
    }
    ExitCode::from(0)
}

/// Entry point: parses CLI arguments, dispatches subcommands, and exits with
/// the D5 verdict code.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str);
    match mode {
        Some("-h" | "--help" | "help") => {
            println!("{}", help_text());
            return ExitCode::from(0);
        }
        Some("-V" | "--version" | "version") => {
            println!("paperproof {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::from(0);
        }
        Some("inspect") => return run_inspect(&args),
        Some("doctor") => return run_doctor(&args),
        Some("completions") => return run_completions(&args),
        Some("mcp") => {
            if args.len() != 1 {
                return usage();
            }
            return ExitCode::from(mcp::run_stdio() as u8);
        }
        Some("mcp-config") => return run_mcp_config(&args),
        Some("verify" | "extract") => {}
        _ => return usage(),
    }

    let extract_mode = mode == Some("extract");
    let mut report: Option<PathBuf> = None;
    let mut bundle: Option<PathBuf> = None;
    let mut format: Option<OutputFormat> = None;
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
            "--format" => {
                i += 1;
                if i >= args.len() {
                    return usage();
                }
                let Some(parsed) = OutputFormat::parse(&args[i]) else {
                    eprintln!("unknown format: {}", args[i]);
                    return usage();
                };
                format = Some(parsed);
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
    let out_fmt = if let Some(f) = format {
        if json && f != OutputFormat::Json {
            eprintln!("conflicting output flags: --json and --format");
            return usage();
        }
        f
    } else if json {
        OutputFormat::Json
    } else {
        OutputFormat::Text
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

    let repo = open_git_repo(&bundle_dir);
    let repo_ref = repo.as_ref().map(|r| r as &dyn RepoFacts);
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
        match out_fmt {
            OutputFormat::Json => println!("{}", format_extract_json(&extraction)),
            OutputFormat::Markdown => {
                print_markdown(&rows, "extract", &report_path, extraction.exit_code(), true)
            }
            OutputFormat::Sarif => print_sarif(&rows, &report_path, true),
            OutputFormat::Github => print_github(&rows, &report_path, extraction.exit_code(), true),
            OutputFormat::Text => {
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
    match out_fmt {
        OutputFormat::Json => println!("{}", format_verify_json(&verdict)),
        OutputFormat::Markdown => {
            print_markdown(&rows, "verify", &report_path, verdict.exit_code(), false);
        }
        OutputFormat::Sarif => print_sarif(&rows, &report_path, false),
        OutputFormat::Github => print_github(&rows, &report_path, verdict.exit_code(), false),
        OutputFormat::Text => {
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
    }
    ExitCode::from(verdict.exit_code() as u8)
}
