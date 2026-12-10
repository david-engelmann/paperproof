//! Read-only stdio Model Context Protocol (MCP) server for `paperproof`.
//!
//! Exposes four read-only, offline tools over newline-delimited JSON-RPC 2.0:
//! `verify_report`, `extract_report`, `inspect_bundle`, and `attest_verdict`.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use paperproof_core::attest::{
    Statement, build_statement, extract_stmt_claims, json_escape, render_attestation,
    status_counts, verify_stmt_claims,
};
use paperproof_core::extract::{Trust, verify_extracted, verify_extracted_source};
use paperproof_core::sha256::sha256_hex;
use paperproof_core::{
    BundleSource, FsBundle, MemoryBundle, MemoryRepo, RepoFacts, Status, verify_report_repo,
    verify_report_source,
};

use crate::GitRepo;
use crate::json::Json;

/// Prints copy-pasteable MCP client configuration for the requested client.
pub fn print_mcp_config(client: &str) -> Result<(), String> {
    match client {
        "claude" | "codex" | "cursor" | "generic" => {
            println!(
                "{{\n  \"mcpServers\": {{\n    \"paperproof\": {{\n      \"command\": \"paperproof\",\n      \"args\": [\"mcp\"]\n    }}\n  }}\n}}"
            );
            Ok(())
        }
        _ => Err(format!("unknown mcp client: {client}")),
    }
}

/// Runs the stdio MCP JSON-RPC 2.0 loop until EOF.
pub fn run_stdio() -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_line(trimmed)
            && (writeln!(out, "{resp}").is_err() || out.flush().is_err())
        {
            return 1;
        }
    }
    0
}

/// Handles a single JSON-RPC 2.0 request line, returning `None` for notifications.
pub fn handle_line(line: &str) -> Option<String> {
    let req = match Json::parse(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(error_resp("null", -32700, &format!("parse error: {e}")));
        }
    };
    let id_raw = req.get("id").map(render_id);
    let Some(method) = req.get("method").and_then(Json::as_str) else {
        return id_raw.map(|id| error_resp(&id, -32600, "missing method"));
    };

    if method == "notifications/initialized" || method == "notifications/cancelled" {
        return None;
    }

    let id = id_raw?;
    let params = req.get("params");

    let result = match method {
        "initialize" => {
            let ver = env!("CARGO_PKG_VERSION");
            Ok(format!(
                "{{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{{\"tools\":{{\"listChanged\":false}}}},\"serverInfo\":{{\"name\":\"paperproof\",\"version\":\"{ver}\"}}}}"
            ))
        }
        "ping" => Ok("{}".to_string()),
        "tools/list" => Ok(tools_list_json()),
        "tools/call" => {
            let Some(p) = params else {
                return Some(error_resp(&id, -32602, "missing params"));
            };
            let Some(name) = p.get("name").and_then(Json::as_str) else {
                return Some(error_resp(&id, -32602, "missing tool name"));
            };
            let empty_args = Json::Obj(Default::default());
            let args = p.get("arguments").unwrap_or(&empty_args);
            match call_tool(name, args) {
                Ok(text) => Ok(tool_result_json(&text, false)),
                Err(msg) => Ok(tool_result_json(&msg, true)),
            }
        }
        other => Err((-32601, format!("method not found: {other}"))),
    };

    match result {
        Ok(payload) => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{payload}}}"
        )),
        Err((code, msg)) => Some(error_resp(&id, code, &msg)),
    }
}

fn render_id(v: &Json) -> String {
    match v {
        Json::Str(s) => format!("\"{}\"", json_escape(s)),
        Json::Num(n) => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                n.to_string()
            }
        }
        Json::Null => "null".to_string(),
        _ => "null".to_string(),
    }
}

fn error_resp(id: &str, code: i32, msg: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":{code},\"message\":\"{}\"}}}}",
        json_escape(msg)
    )
}

fn tool_result_json(text: &str, is_error: bool) -> String {
    format!(
        "{{\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"isError\":{}}}",
        json_escape(text),
        if is_error { "true" } else { "false" }
    )
}

fn tools_list_json() -> String {
    let ro = "\"annotations\":{\"readOnlyHint\":true,\"destructiveHint\":false,\"idempotentHint\":true,\"openWorldHint\":false}";
    let tools = [
        format!(
            "{{\"name\":\"verify_report\",\"description\":\"Verify a marked Markdown work report (- CLAIM: ... [evidence: ...]) offline against a bundle directory or inline files map.\",{ro},\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"report\":{{\"type\":\"string\",\"description\":\"Markdown report text\"}},\"bundle_dir\":{{\"type\":\"string\",\"description\":\"Path to local evidence bundle directory\"}},\"files\":{{\"type\":\"object\",\"description\":\"Inline bundle files map (path -> UTF-8 contents)\",\"additionalProperties\":{{\"type\":\"string\"}}}},\"repo\":{{\"type\":\"object\",\"description\":\"Optional inline git repository facts (commits, parents, diffs)\"}}}},\"required\":[\"report\"],\"additionalProperties\":false}}}}"
        ),
        format!(
            "{{\"name\":\"extract_report\",\"description\":\"Audit an unmarked Markdown work report offline using empirically calibrated prose extraction against a bundle directory or inline files map.\",{ro},\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"report\":{{\"type\":\"string\",\"description\":\"Unmarked Markdown report text\"}},\"bundle_dir\":{{\"type\":\"string\",\"description\":\"Path to local evidence bundle directory\"}},\"files\":{{\"type\":\"object\",\"description\":\"Inline bundle files map (path -> UTF-8 contents)\",\"additionalProperties\":{{\"type\":\"string\"}}}},\"repo\":{{\"type\":\"object\",\"description\":\"Optional inline git repository facts\"}}}},\"required\":[\"report\"],\"additionalProperties\":false}}}}"
        ),
        format!(
            "{{\"name\":\"inspect_bundle\",\"description\":\"Inspect a local evidence bundle directory read-only, listing normalized files, byte sizes, SHA-256 digests, host records, manifest presence, and bundled repo HEAD.\",{ro},\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"bundle_dir\":{{\"type\":\"string\",\"description\":\"Path to local evidence bundle directory\"}}}},\"required\":[\"bundle_dir\"],\"additionalProperties\":false}}}}"
        ),
        format!(
            "{{\"name\":\"attest_verdict\",\"description\":\"Produce a deterministic unsigned in-toto v1 Statement or DSSE envelope for a report and evidence bundle.\",{ro},\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"report\":{{\"type\":\"string\",\"description\":\"Markdown report text\"}},\"mode\":{{\"type\":\"string\",\"enum\":[\"verify\",\"extract\"],\"description\":\"Verification mode (default verify)\"}},\"format\":{{\"type\":\"string\",\"enum\":[\"in-toto\",\"dsse\"],\"description\":\"Output attestation format (default in-toto)\"}},\"report_name\":{{\"type\":\"string\",\"description\":\"Subject name in the Statement (default report.md)\"}},\"bundle_dir\":{{\"type\":\"string\",\"description\":\"Path to local evidence bundle directory\"}},\"files\":{{\"type\":\"object\",\"description\":\"Inline bundle files map\",\"additionalProperties\":{{\"type\":\"string\"}}}},\"repo\":{{\"type\":\"object\",\"description\":\"Optional inline git repository facts\"}}}},\"required\":[\"report\"],\"additionalProperties\":false}}}}"
        ),
    ];
    format!("{{\"tools\":[{}]}}", tools.join(","))
}

fn parse_inline_repo(v: Option<&Json>) -> Result<Option<MemoryRepo>, String> {
    let Some(obj) = v else {
        return Ok(None);
    };
    let mut repo = MemoryRepo::new();
    if let Some(h) = obj.get("head").and_then(Json::as_str) {
        repo.head = Some(h.to_string());
    }
    if let Some(commits) = obj.get("commits").and_then(Json::as_arr) {
        for c in commits {
            if let Some(s) = c.as_str() {
                repo.commits.insert(s.to_string());
            }
        }
    }
    if let Some(parents) = obj.get("parents").and_then(Json::as_obj) {
        for (child, list) in parents {
            if let Some(arr) = list.as_arr() {
                let ps = arr
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect();
                repo.parents.insert(child.clone(), ps);
            }
        }
    }
    if let Some(diffs) = obj.get("diffs").and_then(Json::as_obj) {
        for (range, list) in diffs {
            if let Some((a, b)) = range.split_once("..")
                && let Some(arr) = list.as_arr()
            {
                let files = arr
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect();
                repo.diffs.insert((a.to_string(), b.to_string()), files);
            }
        }
    }
    Ok(Some(repo))
}

fn build_memory_bundle(files_json: &Json) -> Result<MemoryBundle, String> {
    let map = files_json
        .as_obj()
        .ok_or("files must be an object mapping path to string")?;
    let mut bundle = MemoryBundle::new();
    for (k, v) in map {
        let text = v
            .as_str()
            .ok_or("each file value in files must be a string")?;
        bundle.insert(k, text.as_bytes().to_vec())?;
    }
    Ok(bundle)
}

enum BundleTarget {
    Fs(PathBuf),
    Mem(MemoryBundle),
}

fn resolve_target(args: &Json) -> Result<BundleTarget, String> {
    let bundle_dir = args.get("bundle_dir").and_then(Json::as_str);
    let files = args.get("files");
    match (bundle_dir, files) {
        (Some(dir), None) => {
            let p = PathBuf::from(dir);
            if !p.is_dir() {
                return Err(format!("bundle {} is not a directory", p.display()));
            }
            Ok(BundleTarget::Fs(p))
        }
        (None, Some(f)) => Ok(BundleTarget::Mem(build_memory_bundle(f)?)),
        (Some(_), Some(_)) => Err("provide either bundle_dir or files, not both".to_string()),
        (None, None) => Err("provide either bundle_dir or files".to_string()),
    }
}

fn call_tool(name: &str, args: &Json) -> Result<String, String> {
    match name {
        "inspect_bundle" => {
            let dir = args
                .get("bundle_dir")
                .and_then(Json::as_str)
                .ok_or("missing bundle_dir")?;
            let path = PathBuf::from(dir);
            if !path.is_dir() {
                return Err(format!("bundle {} is not a directory", path.display()));
            }
            Ok(crate::inspect_json(&path))
        }
        "verify_report" => {
            let report = args
                .get("report")
                .and_then(Json::as_str)
                .ok_or("missing report")?;
            let mem_repo = parse_inline_repo(args.get("repo"))?;
            let target = resolve_target(args)?;
            let verdict = match &target {
                BundleTarget::Fs(dir) => {
                    let git = crate::open_git_repo(dir);
                    let repo_ref = mem_repo
                        .as_ref()
                        .map(|r| r as &dyn RepoFacts)
                        .or_else(|| git.as_ref().map(|r| r as &dyn RepoFacts));
                    verify_report_repo(report, dir, repo_ref)
                }
                BundleTarget::Mem(mem) => {
                    let repo_ref = mem_repo.as_ref().map(|r| r as &dyn RepoFacts);
                    verify_report_source(report, mem, repo_ref)
                }
            };
            Ok(crate::format_verify_json(&verdict))
        }
        "extract_report" => {
            let report = args
                .get("report")
                .and_then(Json::as_str)
                .ok_or("missing report")?;
            let mem_repo = parse_inline_repo(args.get("repo"))?;
            let target = resolve_target(args)?;
            let extraction = match &target {
                BundleTarget::Fs(dir) => {
                    let git = crate::open_git_repo(dir);
                    let repo_ref = mem_repo
                        .as_ref()
                        .map(|r| r as &dyn RepoFacts)
                        .or_else(|| git.as_ref().map(|r| r as &dyn RepoFacts));
                    verify_extracted(report, dir, repo_ref, None)
                }
                BundleTarget::Mem(mem) => {
                    let repo_ref = mem_repo.as_ref().map(|r| r as &dyn RepoFacts);
                    verify_extracted_source(report, mem, repo_ref, None)
                }
            };
            Ok(crate::format_extract_json(&extraction))
        }
        "attest_verdict" => {
            let report = args
                .get("report")
                .and_then(Json::as_str)
                .ok_or("missing report")?;
            let mode = args.get("mode").and_then(Json::as_str).unwrap_or("verify");
            let fmt = args
                .get("format")
                .and_then(Json::as_str)
                .unwrap_or("in-toto");
            let dsse = match fmt {
                "in-toto" => false,
                "dsse" => true,
                other => return Err(format!("unknown attestation format: {other}")),
            };
            let report_name = args
                .get("report_name")
                .and_then(Json::as_str)
                .unwrap_or("report.md");
            let mem_repo = parse_inline_repo(args.get("repo"))?;
            let target = resolve_target(args)?;
            let report_sha = sha256_hex(report.as_bytes());
            let (manifest_sha, git_head) = match &target {
                BundleTarget::Fs(dir) => {
                    let fs = FsBundle::new(dir);
                    let m = fs.read_file("manifest.json").ok().map(|b| sha256_hex(&b));
                    let h = mem_repo
                        .as_ref()
                        .and_then(|r| r.head.clone())
                        .or_else(|| crate::open_git_repo(dir).and_then(|g| g.head()));
                    (m, h)
                }
                BundleTarget::Mem(mem) => {
                    let m = mem.read_file("manifest.json").ok().map(|b| sha256_hex(&b));
                    let h = mem_repo.as_ref().and_then(|r| r.head.clone());
                    (m, h)
                }
            };
            let stmt = match mode {
                "verify" => {
                    let verdict = match &target {
                        BundleTarget::Fs(dir) => {
                            let git = crate::open_git_repo(dir);
                            let repo_ref = mem_repo
                                .as_ref()
                                .map(|r| r as &dyn RepoFacts)
                                .or_else(|| git.as_ref().map(|r| r as &dyn RepoFacts));
                            verify_report_repo(report, dir, repo_ref)
                        }
                        BundleTarget::Mem(mem) => {
                            let repo_ref = mem_repo.as_ref().map(|r| r as &dyn RepoFacts);
                            verify_report_source(report, mem, repo_ref)
                        }
                    };
                    let statuses: Vec<Status> = verdict.results.iter().map(|r| r.status).collect();
                    let summary = status_counts(&statuses);
                    let claims = verify_stmt_claims(&verdict.results);
                    build_statement(&Statement {
                        mode: "verify",
                        report_name,
                        report_sha256: &report_sha,
                        summary: &summary,
                        claims: &claims,
                        manifest_sha256: manifest_sha.as_deref(),
                        git_head: git_head.as_deref(),
                        exit: verdict.exit_code(),
                    })
                }
                "extract" => {
                    let extraction = match &target {
                        BundleTarget::Fs(dir) => {
                            let git = crate::open_git_repo(dir);
                            let repo_ref = mem_repo
                                .as_ref()
                                .map(|r| r as &dyn RepoFacts)
                                .or_else(|| git.as_ref().map(|r| r as &dyn RepoFacts));
                            verify_extracted(report, dir, repo_ref, None)
                        }
                        BundleTarget::Mem(mem) => {
                            let repo_ref = mem_repo.as_ref().map(|r| r as &dyn RepoFacts);
                            verify_extracted_source(report, mem, repo_ref, None)
                        }
                    };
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
                    let claims = extract_stmt_claims(&extraction.results);
                    build_statement(&Statement {
                        mode: "extract",
                        report_name,
                        report_sha256: &report_sha,
                        summary: &summary,
                        claims: &claims,
                        manifest_sha256: manifest_sha.as_deref(),
                        git_head: git_head.as_deref(),
                        exit: extraction.exit_code(),
                    })
                }
                other => return Err(format!("unknown mode: {other}")),
            };
            let _ = GitRepo {
                dir: PathBuf::new(),
            };
            Ok(render_attestation(stmt, dsse))
        }
        other => Err(format!("unknown tool: {other}")),
    }
}
