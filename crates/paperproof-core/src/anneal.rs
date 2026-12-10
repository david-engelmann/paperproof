//! Offline verifier for `google/anneal` Receipt Schema v3 JSON snapshots.
//!
//! Reads flat bundled snapshots at `records/anneal-NAME.json`, enforcing strict
//! RFC 8259 parsing (including duplicate-key rejection), required v3 fields,
//! overclaim rejection (`selected_unit_verified`), and taint/sandbox/exclusion
//! disclosure rules.

use std::collections::BTreeMap;

use crate::sha256::sha256_hex;
use crate::{EvidenceValue, RecordEvidence, Status, normalize_rel_path, validate_rel_path};

const MAX_JSON_DEPTH: usize = 64;
const EXPECTED_SCHEMA_VERSION: u64 = 3;

const ALLOWED_TAINT_ATOMS: &[&str] = &[
    "sorry_in_proof",
    "unauthenticated_stdlib_crate",
    "unmodeled_unstable_features",
    "unpinned_lean",
    "unsandboxed_elaboration",
];

const ALLOWED_SANDBOXES: &[&str] = &["linux_bwrap", "linux_landlock_seccomp", "none"];

/// Base verdict claimed by `[evidence: anneal NAME verdict == ...]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnealVerdict {
    /// Whole-crate verification succeeded (`crate_verified` or `tainted_crate_verified`).
    CrateVerified,
    /// Scoped verification succeeded (`selected_unit_verified` or `tainted_selected_unit_verified`).
    SelectedUnitVerified,
    /// Verification failed (`unsupported`, `proof_failed`, `compiler_failed`, or `tool_failed`).
    Failed,
}

impl AnnealVerdict {
    /// Canonical lowercase label matching marker syntax.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CrateVerified => "crate_verified",
            Self::SelectedUnitVerified => "selected_unit_verified",
            Self::Failed => "failed",
        }
    }
}

/// Specific `anneal` check requested after parsing the marker.
pub(crate) enum AnnealCheck<'a> {
    Verdict(AnnealVerdict),
    Assumptions(u64),
    Sandbox(&'a str),
    InputSha256 { path: &'a str, want: &'a str },
}

#[derive(Debug, Clone)]
enum JsonVal {
    Null,
    Bool,
    Num(NumVal),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(BTreeMap<String, JsonVal>),
}

#[derive(Debug, Clone)]
struct NumVal {
    raw: String,
    u64_exact: Option<u64>,
}

struct StrictParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> StrictParser<'a> {
    fn parse(input: &'a [u8]) -> Result<JsonVal, String> {
        let mut p = Self {
            bytes: input,
            pos: 0,
        };
        p.skip_ws();
        let val = p.parse_value(0)?;
        p.skip_ws();
        if p.pos != p.bytes.len() {
            return Err("trailing tokens after JSON receipt".to_string());
        }
        Ok(val)
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonVal, String> {
        if depth >= MAX_JSON_DEPTH {
            return Err("JSON nesting depth exceeds limit".to_string());
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal(b"null", JsonVal::Null),
            Some(b't') => self.parse_literal(b"true", JsonVal::Bool),
            Some(b'f') => self.parse_literal(b"false", JsonVal::Bool),
            Some(b'"') => self.parse_string().map(JsonVal::Str),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number().map(JsonVal::Num),
            Some(b) => Err(format!("unexpected byte 0x{b:02x} in JSON receipt")),
            None => Err("unexpected end of JSON receipt".to_string()),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], val: JsonVal) -> Result<JsonVal, String> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err("invalid JSON literal".to_string())
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.next() != Some(b'"') {
            return Err("expected opening quote".to_string());
        }
        let mut out = String::new();
        loop {
            let b = self
                .next()
                .ok_or_else(|| "unterminated JSON string".to_string())?;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self
                        .next()
                        .ok_or_else(|| "unterminated JSON escape".to_string())?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.next() != Some(b'\\') || self.next() != Some(b'u') {
                                    return Err("unpaired UTF-16 high surrogate".to_string());
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err("invalid UTF-16 low surrogate".to_string());
                                }
                                let cp = 0x10000
                                    + (((u32::from(code) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00));
                                let ch = char::from_u32(cp)
                                    .ok_or_else(|| "invalid Unicode scalar".to_string())?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err("unpaired UTF-16 low surrogate".to_string());
                            } else {
                                let ch = char::from_u32(u32::from(code))
                                    .ok_or_else(|| "invalid Unicode scalar".to_string())?;
                                out.push(ch);
                            }
                        }
                        _ => return Err("invalid JSON escape sequence".to_string()),
                    }
                }
                0x00..=0x1F => return Err("unescaped control character in JSON string".to_string()),
                0x20..=0x7F => out.push(b as char),
                _ => {
                    self.pos -= 1;
                    let s = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| "invalid UTF-8 in JSON receipt".to_string())?;
                    let ch = s
                        .chars()
                        .next()
                        .ok_or_else(|| "unexpected end of UTF-8 string".to_string())?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let b = self
                .next()
                .ok_or_else(|| "truncated \\u escape".to_string())?;
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => 10 + (b - b'a'),
                b'A'..=b'F' => 10 + (b - b'A'),
                _ => return Err("invalid hex digit in \\u escape".to_string()),
            };
            val = (val << 4) | u16::from(digit);
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<NumVal, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err("leading zero in JSON number".to_string());
                }
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err("invalid JSON number".to_string()),
        }
        let mut is_plain_int = !self.bytes[start..self.pos].starts_with(b"-");
        if self.peek() == Some(b'.') {
            is_plain_int = false;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("expected digits after decimal point".to_string());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_plain_int = false;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("expected digits in JSON exponent".to_string());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid UTF-8 in number".to_string())?
            .to_string();
        let u64_exact = if is_plain_int {
            raw.parse::<u64>().ok()
        } else {
            None
        };
        Ok(NumVal { raw, u64_exact })
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Arr(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.next() {
                Some(b',') => continue,
                Some(b']') => return Ok(JsonVal::Arr(items)),
                _ => return Err("expected ',' or ']' in JSON array".to_string()),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1;
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Obj(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err("expected object key string".to_string());
            }
            let key = self.parse_string()?;
            if map.contains_key(&key) {
                return Err(format!("duplicate JSON key '{key}'"));
            }
            self.skip_ws();
            if self.next() != Some(b':') {
                return Err(format!("expected ':' after key '{key}'"));
            }
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.next() {
                Some(b',') => continue,
                Some(b'}') => return Ok(JsonVal::Obj(map)),
                _ => return Err("expected ',' or '}' in JSON object".to_string()),
            }
        }
    }
}

struct ParsedAnnealReceipt {
    schema_version: u64,
    status: String,
    verdict: AnnealVerdict,
    taint_reasons: Vec<String>,
    elaboration_sandbox: Option<String>,
    assumptions_count: Option<u64>,
    selected_units: Vec<String>,
    excluded_items_count: usize,
    excluded_traits_count: usize,
    sources: Vec<(String, String)>,
    spec_closure_sha256: Option<String>,
}

fn req_field<'a>(obj: &'a BTreeMap<String, JsonVal>, key: &str) -> Result<&'a JsonVal, String> {
    obj.get(key)
        .ok_or_else(|| format!("missing required receipt field '{key}'"))
}

fn req_str<'a>(obj: &'a BTreeMap<String, JsonVal>, key: &str) -> Result<&'a str, String> {
    match req_field(obj, key)? {
        JsonVal::Str(s) => Ok(s.as_str()),
        _ => Err(format!("receipt field '{key}' must be a string")),
    }
}

fn req_str_array(obj: &BTreeMap<String, JsonVal>, key: &str) -> Result<Vec<String>, String> {
    let JsonVal::Arr(arr) = req_field(obj, key)? else {
        return Err(format!("receipt field '{key}' must be an array"));
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let JsonVal::Str(s) = item else {
            return Err(format!("receipt field '{key}' elements must be strings"));
        };
        out.push(s.clone());
    }
    Ok(out)
}

fn opt_str_array(obj: &BTreeMap<String, JsonVal>, key: &str) -> Result<Vec<String>, String> {
    let Some(val) = obj.get(key) else {
        return Ok(Vec::new());
    };
    let JsonVal::Arr(arr) = val else {
        return Err(format!("receipt field '{key}' must be an array"));
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let JsonVal::Str(s) = item else {
            return Err(format!("receipt field '{key}' elements must be strings"));
        };
        out.push(s.clone());
    }
    Ok(out)
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn parse_receipt(bytes: &[u8]) -> Result<ParsedAnnealReceipt, String> {
    let root_val = StrictParser::parse(bytes)?;
    let JsonVal::Obj(ref root) = root_val else {
        return Err("anneal receipt root must be a JSON object".to_string());
    };

    let schema_version = match req_field(root, "schema_version")? {
        JsonVal::Num(n) => n
            .u64_exact
            .ok_or_else(|| format!("invalid schema_version '{}'", n.raw))?,
        _ => return Err("receipt field 'schema_version' must be an integer".to_string()),
    };
    if schema_version != EXPECTED_SCHEMA_VERSION {
        return Err(format!(
            "unsupported anneal schema_version {schema_version} (expected {EXPECTED_SCHEMA_VERSION})"
        ));
    }

    let status = req_str(root, "status")?.to_string();
    let verdict = match status.as_str() {
        "crate_verified" | "tainted_crate_verified" => AnnealVerdict::CrateVerified,
        "selected_unit_verified" | "tainted_selected_unit_verified" => {
            AnnealVerdict::SelectedUnitVerified
        }
        "unsupported" | "proof_failed" | "compiler_failed" | "tool_failed" => AnnealVerdict::Failed,
        other => return Err(format!("unknown anneal receipt status '{other}'")),
    };

    let taint_reasons = req_str_array(root, "taint_reasons")?;
    for reason in &taint_reasons {
        if !ALLOWED_TAINT_ATOMS.contains(&reason.as_str()) {
            return Err(format!("unknown anneal taint_reasons entry '{reason}'"));
        }
    }

    let spec_closure_sha256 = match root.get("spec_closure_sha256") {
        None | Some(JsonVal::Null) => None,
        Some(JsonVal::Str(s)) => {
            if !is_sha256_hex(s) {
                return Err("spec_closure_sha256 must be 64 lowercase hex characters".to_string());
            }
            Some(s.clone())
        }
        Some(_) => return Err("spec_closure_sha256 must be a string".to_string()),
    };

    if verdict == AnnealVerdict::Failed {
        let phase = req_str(root, "phase")?;
        let detail = req_str(root, "detail")?;
        if phase.trim().is_empty() || detail.trim().is_empty() {
            return Err("failure receipt 'phase' and 'detail' must be non-empty".to_string());
        }
        let elaboration_sandbox = match root.get("elaboration_sandbox") {
            None | Some(JsonVal::Null) => None,
            Some(JsonVal::Str(s)) => {
                if !ALLOWED_SANDBOXES.contains(&s.as_str()) {
                    return Err(format!("unknown elaboration_sandbox '{s}'"));
                }
                Some(s.clone())
            }
            Some(_) => return Err("elaboration_sandbox must be a string".to_string()),
        };
        let excluded_items_count = match root.get("excluded_items") {
            None => 0,
            Some(JsonVal::Arr(arr)) => arr.len(),
            Some(_) => return Err("excluded_items must be an array".to_string()),
        };
        return Ok(ParsedAnnealReceipt {
            schema_version,
            status,
            verdict,
            taint_reasons,
            elaboration_sandbox,
            assumptions_count: None,
            selected_units: Vec::new(),
            excluded_items_count,
            excluded_traits_count: 0,
            sources: Vec::new(),
            spec_closure_sha256,
        });
    }

    let sandbox = req_str(root, "elaboration_sandbox")?.to_string();
    if !ALLOWED_SANDBOXES.contains(&sandbox.as_str()) {
        return Err(format!("unknown elaboration_sandbox '{sandbox}'"));
    }

    let assumptions = req_str_array(root, "assumptions")?;

    let JsonVal::Obj(scope_obj) = req_field(root, "scope")? else {
        return Err("receipt field 'scope' must be an object".to_string());
    };
    let scope_kind = req_str(scope_obj, "kind")?;
    if scope_kind != "crate" && scope_kind != "selected_unit" {
        return Err(format!("unknown receipt scope.kind '{scope_kind}'"));
    }
    let scope_roots = opt_str_array(scope_obj, "roots")?;
    let scope_excluded_traits = opt_str_array(scope_obj, "excluded_traits")?;

    let JsonVal::Arr(selected_arr) = req_field(root, "selected")? else {
        return Err("receipt field 'selected' must be an array".to_string());
    };
    let mut selected_units = Vec::new();
    for item in selected_arr {
        let JsonVal::Obj(obj) = item else {
            return Err("selected[] entries must be objects".to_string());
        };
        let path = req_str(obj, "path")?;
        if path.trim().is_empty() {
            return Err("selected[].path must be non-empty".to_string());
        }
        selected_units.push(path.to_string());
    }
    if selected_units.is_empty() {
        selected_units = scope_roots;
    }

    let excluded_items_count = match root.get("excluded_items") {
        None => 0,
        Some(JsonVal::Arr(arr)) => {
            for item in arr {
                if !matches!(item, JsonVal::Obj(_)) {
                    return Err("excluded_items[] entries must be objects".to_string());
                }
            }
            arr.len()
        }
        Some(_) => return Err("receipt field 'excluded_items' must be an array".to_string()),
    };

    let JsonVal::Arr(sources_arr) = req_field(root, "sources")? else {
        return Err("receipt field 'sources' must be an array".to_string());
    };
    let mut sources = Vec::with_capacity(sources_arr.len());
    for item in sources_arr {
        let JsonVal::Obj(obj) = item else {
            return Err("sources[] entries must be objects".to_string());
        };
        let rel = req_str(obj, "relative_path")?;
        let sha = req_str(obj, "sha256")?;
        if !is_sha256_hex(sha) {
            return Err(format!("sources[].sha256 for '{rel}' must be 64 hex chars"));
        }
        let norm = normalize_rel_path(rel);
        sources.push((norm, sha.to_string()));
    }

    Ok(ParsedAnnealReceipt {
        schema_version,
        status,
        verdict,
        taint_reasons,
        elaboration_sandbox: Some(sandbox),
        assumptions_count: Some(assumptions.len() as u64),
        selected_units,
        excluded_items_count,
        excluded_traits_count: scope_excluded_traits.len(),
        sources,
        spec_closure_sha256,
    })
}

fn extract_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn contains_delimited(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    let mut start = 0;
    while let Some(idx) = haystack[start..].find(needle) {
        let abs = start + idx;
        let before_ok = abs == 0 || !hb[abs - 1].is_ascii_alphanumeric() && hb[abs - 1] != b'_';
        let after = abs + nb.len();
        let after_ok = after == hb.len() || !hb[after].is_ascii_alphanumeric() && hb[after] != b'_';
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn unit_short_name(unit: &str) -> &str {
    let tail = unit.rsplit("::").next().unwrap_or(unit);
    tail.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_')
}

fn check_overclaim(prose: &str, receipt: &ParsedAnnealReceipt) -> Option<String> {
    if receipt.verdict != AnnealVerdict::SelectedUnitVerified {
        return None;
    }
    let words = extract_words(prose);
    let claims_broad_scope = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "crate" | "crates" | "module" | "modules" | "whole-crate" | "entire-crate"
        )
    });
    let claims_verified = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "verified" | "proven" | "proved" | "proves" | "verifies"
        )
    });
    if !(claims_broad_scope && claims_verified) {
        return None;
    }
    if receipt.selected_units.is_empty() {
        return Some(
            "overclaim: report claims crate/module verified against selected_unit_verified receipt"
                .to_string(),
        );
    }
    let missing: Vec<&str> = receipt
        .selected_units
        .iter()
        .filter(|unit| {
            let full_hit = prose.contains(unit.as_str());
            let short = unit_short_name(unit);
            let short_hit = !short.is_empty() && contains_delimited(prose, short);
            !(full_hit || short_hit)
        })
        .map(String::as_str)
        .collect();
    if missing.is_empty() {
        None
    } else {
        Some(format!(
            "overclaim: report claims crate/module verified against selected_unit_verified without naming selected unit(s): {}",
            missing.join(", ")
        ))
    }
}

fn atom_disclosed(prose_lower: &str, atom: &str) -> bool {
    if prose_lower.contains(atom) {
        return true;
    }
    match atom {
        "unsandboxed_elaboration" => {
            prose_lower.contains("unsandboxed")
                || prose_lower.contains("without sandbox")
                || prose_lower.contains("no sandbox")
                || prose_lower.contains("sandbox none")
                || prose_lower.contains("sandbox=none")
        }
        "sorry_in_proof" => prose_lower.contains("sorry"),
        "unpinned_lean" => prose_lower.contains("unpinned"),
        "unmodeled_unstable_features" => prose_lower.contains("unstable"),
        "unauthenticated_stdlib_crate" => {
            prose_lower.contains("unauthenticated") || prose_lower.contains("stdlib_crate")
        }
        _ => false,
    }
}

fn check_taint_disclosure(prose: &str, receipt: &ParsedAnnealReceipt) -> Option<String> {
    let lower = prose.to_ascii_lowercase();
    for atom in &receipt.taint_reasons {
        if !atom_disclosed(&lower, atom) {
            return Some(format!(
                "receipt carries undisclosed taint '{atom}' (report line must state it)"
            ));
        }
    }
    if receipt.status.starts_with("tainted_") && receipt.taint_reasons.is_empty() {
        let mentions_taint = lower.contains("tainted") || lower.contains("taint");
        if !mentions_taint {
            return Some(format!(
                "receipt status is '{}' (tainted), which the report line must state",
                receipt.status
            ));
        }
    }
    if receipt.elaboration_sandbox.as_deref() == Some("none")
        && !atom_disclosed(&lower, "unsandboxed_elaboration")
    {
        return Some(
            "receipt used unsandboxed elaboration ('none'), which the report line must state"
                .to_string(),
        );
    }
    if (receipt.excluded_items_count > 0 || receipt.excluded_traits_count > 0)
        && !(lower.contains("excluded")
            || lower.contains("excluding")
            || lower.contains("excludes")
            || lower.contains("exclusion"))
    {
        let total = receipt.excluded_items_count + receipt.excluded_traits_count;
        return Some(format!(
            "receipt has {total} excluded item/trait entry(s), which the report line must state"
        ));
    }
    None
}

fn build_evidence(cited: &str, bytes: &[u8], receipt: &ParsedAnnealReceipt) -> RecordEvidence {
    let mut fields = vec![
        (
            "schema_version".to_string(),
            EvidenceValue::Number(receipt.schema_version.to_string()),
        ),
        (
            "status".to_string(),
            EvidenceValue::Text(receipt.status.clone()),
        ),
        (
            "elaboration_sandbox".to_string(),
            EvidenceValue::Text(
                receipt
                    .elaboration_sandbox
                    .clone()
                    .unwrap_or_else(|| "absent".to_string()),
            ),
        ),
        (
            "taint_count".to_string(),
            EvidenceValue::Number(receipt.taint_reasons.len().to_string()),
        ),
        (
            "excluded_items_count".to_string(),
            EvidenceValue::Number(receipt.excluded_items_count.to_string()),
        ),
    ];
    if let Some(n) = receipt.assumptions_count {
        fields.push((
            "assumptions_count".to_string(),
            EvidenceValue::Number(n.to_string()),
        ));
    }
    if let Some(ref sc) = receipt.spec_closure_sha256 {
        fields.push((
            "spec_closure_sha256".to_string(),
            EvidenceValue::Text(sc.clone()),
        ));
    }
    RecordEvidence {
        path: cited.to_string(),
        sha256: sha256_hex(bytes),
        fields,
    }
}

/// Validates and normalizes `NAME` for `records/anneal-NAME.json`.
pub(crate) fn valid_anneal_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains("..")
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err("invalid anneal receipt name".to_string());
    }
    let path = format!("records/anneal-{name}.json");
    validate_rel_path(&path).map_err(|_| "anneal receipt path escapes bundle".to_string())?;
    Ok(name.to_string())
}

/// Verifies an `anneal` evidence claim against the bytes of `records/anneal-NAME.json`.
pub(crate) fn check_anneal_receipt(
    cited: &str,
    bytes: &[u8],
    claim_prose: &str,
    req: AnnealCheck<'_>,
) -> (Status, String, Option<RecordEvidence>) {
    let receipt = match parse_receipt(bytes) {
        Ok(r) => r,
        Err(err) => return (Status::Malformed, err, None),
    };
    let evidence = Some(build_evidence(cited, bytes, &receipt));

    let direct = match req {
        AnnealCheck::Verdict(want) => {
            if receipt.verdict == want {
                Ok(format!(
                    "receipt records {} (status {})",
                    want.as_str(),
                    receipt.status
                ))
            } else {
                Err((
                    Status::Contradicted,
                    format!(
                        "report says {}, receipt records {} (status {})",
                        want.as_str(),
                        receipt.verdict.as_str(),
                        receipt.status
                    ),
                ))
            }
        }
        AnnealCheck::Assumptions(want) => match receipt.assumptions_count {
            Some(actual) if actual == want => Ok(format!("receipt lists {actual} assumption(s)")),
            Some(actual) => Err((
                Status::Contradicted,
                format!("report says {want} assumption(s), receipt lists {actual}"),
            )),
            None => Err((
                Status::Unverifiable,
                format!(
                    "failure receipt (status {}) carries no assumptions array",
                    receipt.status
                ),
            )),
        },
        AnnealCheck::Sandbox(want) => match receipt.elaboration_sandbox.as_deref() {
            Some(actual) if actual == want => Ok(format!("receipt records sandbox {actual}")),
            Some(actual) => Err((
                Status::Contradicted,
                format!("report says sandbox {want}, receipt records {actual}"),
            )),
            None => Err((
                Status::Unverifiable,
                format!(
                    "failure receipt (status {}) carries no elaboration_sandbox",
                    receipt.status
                ),
            )),
        },
        AnnealCheck::InputSha256 { path, want } => {
            if receipt.verdict == AnnealVerdict::Failed {
                Err((
                    Status::Unverifiable,
                    format!(
                        "failure receipt (status {}) carries no verified input sources",
                        receipt.status
                    ),
                ))
            } else {
                let norm = normalize_rel_path(path);
                match receipt.sources.iter().find(|(p, _)| p == &norm) {
                    Some((_, actual)) if actual == want => {
                        Ok(format!("receipt source {norm} sha256 matches"))
                    }
                    Some((_, actual)) => Err((
                        Status::Contradicted,
                        format!(
                            "report says {} sha256 {}..., receipt says {}...",
                            norm,
                            &want[..12],
                            &actual[..12]
                        ),
                    )),
                    None => Err((
                        Status::Unverifiable,
                        format!("receipt records no input source for {norm}"),
                    )),
                }
            }
        }
    };

    if let Err((st, msg)) = direct {
        return (st, msg, evidence);
    }

    if let Some(overclaim_msg) = check_overclaim(claim_prose, &receipt) {
        return (Status::Contradicted, overclaim_msg, evidence);
    }

    if let Some(taint_msg) = check_taint_disclosure(claim_prose, &receipt) {
        return (Status::Unverifiable, taint_msg, evidence);
    }

    (Status::Ok, direct.unwrap(), evidence)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemoryBundle, verify_report_source};

    fn sample_receipt(
        status: &str,
        sandbox: &str,
        taint_json: &str,
        extra_fields: &str,
    ) -> Vec<u8> {
        format!(
            r#"{{
  "schema_version": 3,
  "status": "{status}",
  "taint_reasons": {taint_json},
  "elaboration_sandbox": "{sandbox}",
  "spec_closure_sha256": "4aaec13b8608846a0562c93fc22cdcbb46c081607658201903f76b60b928fc97",
  "scope": {{
    "kind": "{}",
    "roots": ["zero"]
  }},
  "selected": [
    {{ "def_id": 1, "path": "scalar::zero", "body_index": 0 }}
  ],
  "sources": [
    {{
      "relative_path": "src/lib.rs",
      "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    }}
  ],
  "assumptions": [
    "Rust MIR semantics"
  ]{extra_fields}
}}"#,
            if status.ends_with("crate_verified") {
                "crate"
            } else {
                "selected_unit"
            }
        )
        .into_bytes()
    }

    #[test]
    fn crate_verified_checks_all_four_marker_forms() {
        let mut bundle = MemoryBundle::new();
        bundle
            .insert(
                "records/anneal-ok.json",
                sample_receipt("crate_verified", "linux_bwrap", "[]", ""),
            )
            .unwrap();
        let report = "\
- CLAIM: whole crate passed formal verification [evidence: anneal ok verdict == crate_verified]
- CLAIM: proof depends on one assumption [evidence: anneal ok assumptions == 1]
- CLAIM: Lean elaborated under bubblewrap [evidence: anneal ok sandbox == linux_bwrap]
- CLAIM: input digest matches src/lib.rs [evidence: anneal ok input src/lib.rs sha256 == aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa]
";
        let v = verify_report_source(report, &bundle, None);
        assert_eq!(v.exit_code(), 0);
        assert!(v.results.iter().all(|r| r.status == Status::Ok));
        assert!(v.results[0].evidence.is_some());
    }

    #[test]
    fn overclaim_on_selected_unit_verified_is_contradicted_unless_unit_named() {
        let mut bundle = MemoryBundle::new();
        bundle
            .insert(
                "records/anneal-scoped.json",
                sample_receipt("selected_unit_verified", "linux_landlock_seccomp", "[]", ""),
            )
            .unwrap();
        let overclaim = "- CLAIM: the entire crate is verified sound [evidence: anneal scoped verdict == selected_unit_verified]\n";
        let v1 = verify_report_source(overclaim, &bundle, None);
        assert_eq!(v1.results[0].status, Status::Contradicted);
        assert_eq!(v1.exit_code(), 1);
        assert!(v1.results[0].detail.contains("overclaim"));

        let module_overclaim = "- CLAIM: the math module is proven bug-free [evidence: anneal scoped verdict == selected_unit_verified]\n";
        let v2 = verify_report_source(module_overclaim, &bundle, None);
        assert_eq!(v2.results[0].status, Status::Contradicted);

        let scoped_ok = "- CLAIM: the crate verified unit zero [evidence: anneal scoped verdict == selected_unit_verified]\n";
        let v3 = verify_report_source(scoped_ok, &bundle, None);
        assert_eq!(v3.results[0].status, Status::Ok);
        assert_eq!(v3.exit_code(), 0);
    }

    #[test]
    fn taint_unsandboxed_and_excluded_items_fail_closed_unless_stated() {
        let mut bundle = MemoryBundle::new();
        bundle
            .insert(
                "records/anneal-unsandboxed.json",
                sample_receipt(
                    "tainted_selected_unit_verified",
                    "none",
                    r#"["unsandboxed_elaboration"]"#,
                    "",
                ),
            )
            .unwrap();
        bundle
            .insert(
                "records/anneal-excluded.json",
                sample_receipt(
                    "crate_verified",
                    "linux_bwrap",
                    "[]",
                    r#", "excluded_items": [{"def_id": 2, "path": "Tag::fmt"}]"#,
                ),
            )
            .unwrap();

        let silent_taint = "- CLAIM: function zero passed [evidence: anneal unsandboxed verdict == selected_unit_verified]\n";
        let v1 = verify_report_source(silent_taint, &bundle, None);
        assert_eq!(v1.results[0].status, Status::Unverifiable);
        assert_eq!(v1.exit_code(), 3);

        let disclosed_taint = "- CLAIM: function zero passed with unsandboxed elaboration [evidence: anneal unsandboxed verdict == selected_unit_verified]\n";
        let v2 = verify_report_source(disclosed_taint, &bundle, None);
        assert_eq!(v2.results[0].status, Status::Ok);

        let silent_excl =
            "- CLAIM: crate verified clean [evidence: anneal excluded verdict == crate_verified]\n";
        let v3 = verify_report_source(silent_excl, &bundle, None);
        assert_eq!(v3.results[0].status, Status::Unverifiable);
        assert_eq!(v3.exit_code(), 3);

        let disclosed_excl = "- CLAIM: crate verified with excluded items disclosed [evidence: anneal excluded verdict == crate_verified]\n";
        let v4 = verify_report_source(disclosed_excl, &bundle, None);
        assert_eq!(v4.results[0].status, Status::Ok);
    }

    #[test]
    fn unknown_schema_duplicate_keys_and_missing_fields_are_malformed_exit_2() {
        let mut bundle = MemoryBundle::new();
        bundle
            .insert(
                "records/anneal-v2.json",
                br#"{"schema_version":2,"status":"crate_verified","taint_reasons":[]}"#.to_vec(),
            )
            .unwrap();
        bundle
            .insert(
                "records/anneal-dup.json",
                br#"{"schema_version":3,"schema_version":3,"status":"crate_verified","taint_reasons":[]}"#.to_vec(),
            )
            .unwrap();
        bundle
            .insert(
                "records/anneal-nested-dup.json",
                br#"{"schema_version":3,"status":"crate_verified","taint_reasons":[],"elaboration_sandbox":"linux_bwrap","scope":{"kind":"crate","kind":"crate"},"selected":[],"sources":[],"assumptions":[]}"#.to_vec(),
            )
            .unwrap();
        bundle
            .insert(
                "records/anneal-missing.json",
                br#"{"schema_version":3,"status":"crate_verified","taint_reasons":[]}"#.to_vec(),
            )
            .unwrap();

        for name in ["v2", "dup", "nested-dup", "missing"] {
            let r = format!(
                "- CLAIM: bad receipt {name} [evidence: anneal {name} verdict == crate_verified]\n"
            );
            let v = verify_report_source(&r, &bundle, None);
            assert_eq!(v.results[0].status, Status::Malformed, "case {name}");
            assert_eq!(v.exit_code(), 2, "case {name}");
        }
    }

    #[test]
    fn failure_receipt_and_escaping_paths() {
        let mut bundle = MemoryBundle::new();
        bundle
            .insert(
                "records/anneal-fail.json",
                br#"{"schema_version":3,"status":"proof_failed","taint_reasons":[],"phase":"audit","detail":"Lean theorem failed"}"#.to_vec(),
            )
            .unwrap();

        let r_ok = "- CLAIM: proof failed as reported [evidence: anneal fail verdict == failed]\n";
        assert_eq!(verify_report_source(r_ok, &bundle, None).exit_code(), 0);

        let r_bad = "- CLAIM: passed cleanly [evidence: anneal fail verdict == crate_verified]\n";
        assert_eq!(verify_report_source(r_bad, &bundle, None).exit_code(), 1);

        let r_escape = "- CLAIM: bad name [evidence: anneal ../escape verdict == crate_verified]\n";
        assert_eq!(verify_report_source(r_escape, &bundle, None).exit_code(), 2);

        let r_path_escape = "- CLAIM: bad input [evidence: anneal fail input ../src/lib.rs sha256 == aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa]\n";
        assert_eq!(
            verify_report_source(r_path_escape, &bundle, None).exit_code(),
            2
        );
    }

    #[test]
    fn real_alpha_17_fixtures_from_disk() {
        let example_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("anneal");
        let bundle = crate::FsBundle::new(example_dir.join("bundle"));

        let clean = std::fs::read_to_string(example_dir.join("report.md")).unwrap();
        let v_clean = verify_report_source(&clean, &bundle, None);
        assert_eq!(v_clean.claims_checked(), 8);
        assert_eq!(
            v_clean.exit_code(),
            0,
            "clean results: {:?}",
            v_clean.results
        );

        let overclaim = std::fs::read_to_string(example_dir.join("report-overclaim.md")).unwrap();
        let v_over = verify_report_source(&overclaim, &bundle, None);
        assert_eq!(v_over.exit_code(), 1, "overclaim: {:?}", v_over.results);

        let tainted = std::fs::read_to_string(example_dir.join("report-tainted.md")).unwrap();
        let v_taint = verify_report_source(&tainted, &bundle, None);
        assert_eq!(v_taint.exit_code(), 3, "tainted: {:?}", v_taint.results);
    }
}
