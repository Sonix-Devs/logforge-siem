//! Seven built-in log parsers, custom field mapping application, redaction, enrichment, and deduplication hashing.

use crate::enrich::LocalEnricher;
use crate::redact::Redactor;
use crate::timestamp::normalize_timestamp;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use logforge_core::{FieldMapping, LogforgeError, ParsedEventDraft, ParserKind, Result, Severity};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Shared context passed into `parse_and_normalize`.
#[derive(Debug, Clone)]
pub struct ParseContext {
    pub source_tz: Tz,
    pub file_mtime: Option<DateTime<Utc>>,
    pub reference_now: DateTime<Utc>,
    pub raw_line_limit: usize,
    pub mappings: Vec<FieldMapping>,
    pub redactor: Redactor,
    pub enricher: LocalEnricher,
}

impl ParseContext {
    pub fn new(reference_now: DateTime<Utc>) -> Self {
        Self {
            source_tz: chrono_tz::UTC,
            file_mtime: None,
            reference_now,
            raw_line_limit: 16_384,
            mappings: Vec::new(),
            redactor: Redactor::default(),
            enricher: LocalEnricher::default(),
        }
    }
}

/// Truncates any raw log line safely on a UTF-8 char boundary.
pub fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    input[..end].to_string()
}

/// Parses one line with `parser`, applies field mappings, redacts sensitive tokens before storage, and enriches locally.
/// Never panics on arbitrary, truncated, binary-ish, or hostile input.
pub fn parse_and_normalize(
    parser: ParserKind,
    line: &str,
    ctx: &ParseContext,
) -> Result<ParsedEventDraft> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    if trimmed.trim().is_empty() {
        return Err(LogforgeError::Parse {
            parser: parser.as_str().to_string(),
            reason: "empty line".to_string(),
        });
    }

    let bounded = truncate_utf8(trimmed, ctx.raw_line_limit);
    let mut draft = match parser {
        ParserKind::JsonLines => parse_json_line(&bounded, ctx)?,
        ParserKind::Rfc5424 => parse_rfc5424(&bounded, ctx)?,
        ParserKind::Rfc3164 => parse_rfc3164(&bounded, ctx)?,
        ParserKind::Cef => parse_cef(&bounded, ctx)?,
        ParserKind::Leef => parse_leef(&bounded, ctx)?,
        ParserKind::WebCombined => parse_web_combined(&bounded, ctx)?,
        ParserKind::KeyValue => parse_key_value_line(&bounded, ctx)?,
    };

    apply_custom_mappings(parser, &ctx.mappings, &mut draft);
    ctx.redactor.apply_to_draft(&mut draft);
    ctx.enricher.enrich(&mut draft);
    Ok(draft)
}

/// Computes the deterministic SHA-256 deduplication hash from `source_id`, normalized fields, and time bucket.
pub fn compute_dedup_hash(source_id: i64, draft: &ParsedEventDraft, bucket_seconds: i64) -> String {
    let bucket_span = bucket_seconds.max(1);
    let time_bucket = draft.event_ts.timestamp().div_euclid(bucket_span);
    let fields_json = serde_json::to_string(&draft.fields).unwrap_or_default();

    let mut hasher = Sha256::new();
    hasher.update(source_id.to_le_bytes());
    hasher.update(b"|");
    hasher.update(time_bucket.to_le_bytes());
    for opt in [
        draft.host.as_deref(),
        draft.user.as_deref(),
        draft.src_ip.as_deref(),
        draft.dst_ip.as_deref(),
        draft.action.as_deref(),
        draft.outcome.as_deref(),
        draft.process.as_deref(),
    ] {
        hasher.update(b"|");
        hasher.update(opt.unwrap_or("").as_bytes());
    }
    hasher.update(b"|");
    hasher.update(draft.src_port.unwrap_or(0).to_le_bytes());
    hasher.update(b"|");
    hasher.update(draft.dst_port.unwrap_or(0).to_le_bytes());
    hasher.update(b"|");
    hasher.update(draft.severity.as_str().as_bytes());
    hasher.update(b"|");
    hasher.update(draft.message.as_bytes());
    hasher.update(b"|");
    hasher.update(fields_json.as_bytes());
    hex::encode(hasher.finalize())
}

fn apply_custom_mappings(
    parser: ParserKind,
    mappings: &[FieldMapping],
    draft: &mut ParsedEventDraft,
) {
    for m in mappings.iter().filter(|m| m.parser == parser) {
        let Some(val) = draft.fields.get(&m.raw_field).cloned() else {
            continue;
        };
        let as_str = match &val {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        };
        let Some(s) = as_str else {
            continue;
        };
        assign_schema_target(draft, &m.target_field, &s);
    }
}

fn assign_schema_target(draft: &mut ParsedEventDraft, target: &str, value: &str) {
    match target {
        "host" => draft.host = Some(value.to_string()),
        "user" => draft.user = Some(value.to_string()),
        "src_ip" => draft.src_ip = Some(value.to_string()),
        "dst_ip" => draft.dst_ip = Some(value.to_string()),
        "src_port" => draft.src_port = value.parse().ok(),
        "dst_port" => draft.dst_port = value.parse().ok(),
        "action" => draft.action = Some(value.to_string()),
        "outcome" => draft.outcome = Some(value.to_string()),
        "process" => draft.process = Some(value.to_string()),
        "severity" => {
            if let Some(sev) = Severity::parse(value) {
                draft.severity = sev;
            }
        }
        "message" => draft.message = value.to_string(),
        other => {
            let key = other.strip_prefix("fields.").unwrap_or(other);
            draft
                .fields
                .insert(key.to_string(), Value::String(value.to_string()));
        }
    }
}

// -----------------------------------------------------------------------------
// 1. JSON Lines Parser
// -----------------------------------------------------------------------------

fn parse_json_line(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let val: Value = serde_json::from_str(line).map_err(|e| LogforgeError::Parse {
        parser: "json_lines".to_string(),
        reason: format!("invalid JSON: {e}"),
    })?;
    let Value::Object(map) = val else {
        return Err(LogforgeError::Parse {
            parser: "json_lines".to_string(),
            reason: "top-level JSON value must be an object".to_string(),
        });
    };

    let mut fields = BTreeMap::new();
    let mut ts_raw: Option<String> = None;
    let mut draft = empty_draft(line, ctx.reference_now);

    for (k, v) in map {
        let scalar_str = match &v {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        };
        match k.to_ascii_lowercase().as_str() {
            "ts" | "timestamp" | "@timestamp" | "time" => {
                ts_raw = scalar_str;
            }
            "host" | "hostname" | "computer" => draft.host = scalar_str,
            "user" | "username" | "account" | "target_user" => draft.user = scalar_str,
            "src_ip" | "source_ip" | "client_ip" | "src" => draft.src_ip = scalar_str,
            "dst_ip" | "dest_ip" | "destination_ip" | "dst" => draft.dst_ip = scalar_str,
            "src_port" | "sport" => {
                draft.src_port = scalar_str.and_then(|s| s.parse().ok());
            }
            "dst_port" | "dport" => {
                draft.dst_port = scalar_str.and_then(|s| s.parse().ok());
            }
            "action" | "event_action" => draft.action = scalar_str,
            "outcome" | "status" | "result" => draft.outcome = scalar_str,
            "process" | "app" | "service" => draft.process = scalar_str,
            "severity" | "level" => {
                if let Some(s) = scalar_str {
                    draft.severity = Severity::parse(&s).unwrap_or(Severity::Informational);
                }
            }
            "message" | "msg" => {
                if let Some(s) = scalar_str {
                    draft.message = s;
                }
            }
            _ => {
                fields.insert(k, v);
            }
        }
    }

    if let Some(ts_text) = ts_raw {
        let norm = normalize_timestamp(&ts_text, ctx.source_tz, ctx.file_mtime, ctx.reference_now)?;
        draft.event_ts = norm.utc;
        draft.original_ts = norm.original;
        draft.clock_skew_seconds = norm.clock_skew_seconds;
    }

    if draft.message.is_empty() {
        draft.message = match (&draft.action, &draft.outcome) {
            (Some(a), Some(o)) => format!("{a} ({o})"),
            (Some(a), None) => a.clone(),
            _ => line.to_string(),
        };
    }
    draft.fields = fields;
    Ok(draft)
}

// -----------------------------------------------------------------------------
// 2. RFC 5424 Syslog Parser
// -----------------------------------------------------------------------------

fn parse_rfc5424(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let (pri, rest) = parse_syslog_pri(line).ok_or_else(|| LogforgeError::Parse {
        parser: "rfc5424".to_string(),
        reason: "missing <PRI> header".to_string(),
    })?;
    let Some(after_ver) = rest.strip_prefix("1 ") else {
        return Err(LogforgeError::Parse {
            parser: "rfc5424".to_string(),
            reason: "missing RFC 5424 version '1'".to_string(),
        });
    };

    let (ts_tok, rest) = next_ws_token(after_ver).ok_or_else(|| LogforgeError::Parse {
        parser: "rfc5424".to_string(),
        reason: "missing TIMESTAMP".to_string(),
    })?;
    let (host_tok, rest) = next_ws_token(rest).ok_or_else(|| LogforgeError::Parse {
        parser: "rfc5424".to_string(),
        reason: "missing HOSTNAME".to_string(),
    })?;
    let (app_tok, rest) = next_ws_token(rest).ok_or_else(|| LogforgeError::Parse {
        parser: "rfc5424".to_string(),
        reason: "missing APP-NAME".to_string(),
    })?;
    let (procid_tok, rest) = next_ws_token(rest).ok_or_else(|| LogforgeError::Parse {
        parser: "rfc5424".to_string(),
        reason: "missing PROCID".to_string(),
    })?;
    let (msgid_tok, mut rest) = next_ws_token(rest).ok_or_else(|| LogforgeError::Parse {
        parser: "rfc5424".to_string(),
        reason: "missing MSGID".to_string(),
    })?;

    let mut draft = empty_draft(line, ctx.reference_now);
    draft.severity = syslog_pri_severity(pri);
    if ts_tok != "-" {
        let norm = normalize_timestamp(ts_tok, ctx.source_tz, ctx.file_mtime, ctx.reference_now)?;
        draft.event_ts = norm.utc;
        draft.original_ts = norm.original;
        draft.clock_skew_seconds = norm.clock_skew_seconds;
    }
    if host_tok != "-" {
        draft.host = Some(host_tok.to_string());
    }
    if app_tok != "-" {
        draft.process = Some(app_tok.to_string());
    }
    if procid_tok != "-" {
        draft
            .fields
            .insert("procid".to_string(), Value::String(procid_tok.to_string()));
    }
    if msgid_tok != "-" {
        draft
            .fields
            .insert("msgid".to_string(), Value::String(msgid_tok.to_string()));
    }

    // Structured data: `-` or one or more `[sd_id k="v" ...]` blocks
    rest = rest.trim_start();
    if let Some(after_nil) = rest.strip_prefix('-') {
        rest = after_nil.trim_start();
    } else {
        while rest.starts_with('[') {
            let Some(close_idx) = find_unescaped_bracket(rest) else {
                return Err(LogforgeError::Parse {
                    parser: "rfc5424".to_string(),
                    reason: "unclosed structured-data bracket".to_string(),
                });
            };
            let sd_content = &rest[1..close_idx];
            if let Some((_, kv_part)) = sd_content.split_once(' ') {
                populate_kv_pairs(kv_part, &mut draft);
            }
            rest = rest[close_idx + 1..].trim_start();
        }
    }

    let msg = rest.strip_prefix('\u{feff}').unwrap_or(rest).trim();
    populate_kv_pairs(msg, &mut draft);
    extract_common_message_clues(msg, &mut draft);
    draft.message = msg.to_string();
    Ok(draft)
}

fn find_unescaped_bracket(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 1;
    let mut in_quotes = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => {
                in_quotes = !in_quotes;
                i += 1;
            }
            b']' if !in_quotes => return Some(i),
            _ => i += 1,
        }
    }
    None
}

// -----------------------------------------------------------------------------
// 3. RFC 3164 Syslog Parser
// -----------------------------------------------------------------------------

fn parse_rfc3164(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let mut draft = empty_draft(line, ctx.reference_now);
    let rest = if let Some((pri, r)) = parse_syslog_pri(line) {
        draft.severity = syslog_pri_severity(pri);
        r
    } else {
        line
    };

    // Expect Month Day HH:MM:SS Host Tag: Message
    let mut parts = rest.split_whitespace();
    let (Some(mon), Some(day), Some(clock), Some(host)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LogforgeError::Parse {
            parser: "rfc3164".to_string(),
            reason: "incomplete BSD syslog header".to_string(),
        });
    };

    let ts_candidate = format!("{mon} {day} {clock}");
    let norm = normalize_timestamp(
        &ts_candidate,
        ctx.source_tz,
        ctx.file_mtime,
        ctx.reference_now,
    )?;
    draft.event_ts = norm.utc;
    draft.original_ts = norm.original;
    draft.clock_skew_seconds = norm.clock_skew_seconds;
    draft.host = Some(host.to_string());

    let host_pos = rest
        .find(host)
        .map(|idx| idx + host.len())
        .unwrap_or(rest.len());
    let tail = rest[host_pos..].trim_start();
    if let Some((tag, msg)) = tail.split_once(':') {
        let proc_name = tag.split('[').next().unwrap_or(tag).trim();
        if !proc_name.is_empty() && !proc_name.contains(' ') {
            draft.process = Some(proc_name.to_string());
        }
        let body = msg.trim();
        populate_kv_pairs(body, &mut draft);
        extract_common_message_clues(body, &mut draft);
        draft.message = body.to_string();
    } else {
        extract_common_message_clues(tail, &mut draft);
        draft.message = tail.to_string();
    }
    Ok(draft)
}

// -----------------------------------------------------------------------------
// 4. CEF (Common Event Format) Parser
// -----------------------------------------------------------------------------

fn parse_cef(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let cef_pos = line.find("CEF:").ok_or_else(|| LogforgeError::Parse {
        parser: "cef".to_string(),
        reason: "missing CEF: prefix".to_string(),
    })?;
    let cef_body = &line[cef_pos + 4..];
    let pipes = split_unescaped_pipes(cef_body, 7).ok_or_else(|| LogforgeError::Parse {
        parser: "cef".to_string(),
        reason: "CEF header requires 7 pipe-separated fields".to_string(),
    })?;

    let mut draft = empty_draft(line, ctx.reference_now);
    draft
        .fields
        .insert("cef_version".to_string(), Value::String(pipes[0].clone()));
    draft
        .fields
        .insert("device_vendor".to_string(), Value::String(pipes[1].clone()));
    draft.process = Some(pipes[2].clone());
    draft.fields.insert(
        "device_version".to_string(),
        Value::String(pipes[3].clone()),
    );
    draft
        .fields
        .insert("signature_id".to_string(), Value::String(pipes[4].clone()));
    draft.message = pipes[5].clone();
    draft.severity = map_numeric_severity_10(&pipes[6]);

    let ext = &pipes[7];
    populate_kv_pairs(ext, &mut draft);
    if let Some(Value::String(rt)) = draft.fields.remove("rt") {
        if let Ok(norm) = normalize_timestamp(&rt, ctx.source_tz, ctx.file_mtime, ctx.reference_now)
        {
            draft.event_ts = norm.utc;
            draft.original_ts = norm.original;
            draft.clock_skew_seconds = norm.clock_skew_seconds;
        }
    }
    Ok(draft)
}

// -----------------------------------------------------------------------------
// 5. LEEF (Log Event Extended Format) Parser
// -----------------------------------------------------------------------------

fn parse_leef(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let leef_pos = line.find("LEEF:").ok_or_else(|| LogforgeError::Parse {
        parser: "leef".to_string(),
        reason: "missing LEEF: prefix".to_string(),
    })?;
    let body = &line[leef_pos + 5..];
    let is_v2 = body.starts_with("2.0|");
    let parts = if is_v2 {
        split_unescaped_pipes(body, 6).or_else(|| split_unescaped_pipes(body, 5))
    } else {
        split_unescaped_pipes(body, 5)
    }
    .ok_or_else(|| LogforgeError::Parse {
        parser: "leef".to_string(),
        reason: "incomplete LEEF pipe header".to_string(),
    })?;

    let mut draft = empty_draft(line, ctx.reference_now);
    draft.process = Some(parts[2].clone());
    draft.action = Some(parts[4].clone());
    draft.message = format!("{} {}", parts[2], parts[4]);

    let (delim, attrs) = if parts.len() == 7 {
        let d = parts[5].chars().next().unwrap_or('\t');
        (d, parts[6].as_str())
    } else {
        ('\t', parts[5].as_str())
    };

    for pair in attrs.split(delim) {
        if let Some((k, v)) = pair.trim().split_once('=') {
            apply_kv_attr(k.trim(), v.trim(), &mut draft, ctx);
        }
    }
    Ok(draft)
}

// -----------------------------------------------------------------------------
// 6. Nginx / Apache Combined Log Parser
// -----------------------------------------------------------------------------

fn parse_web_combined(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    // client_ip ident user [timestamp] "METHOD path proto" status bytes "referer" "ua"
    let (src_ip, rest) = next_ws_token(line).ok_or_else(|| LogforgeError::Parse {
        parser: "web_combined".to_string(),
        reason: "missing client IP".to_string(),
    })?;
    let (_ident, rest) = next_ws_token(rest).ok_or_else(|| LogforgeError::Parse {
        parser: "web_combined".to_string(),
        reason: "missing ident field".to_string(),
    })?;
    let (user_tok, rest) = next_ws_token(rest).ok_or_else(|| LogforgeError::Parse {
        parser: "web_combined".to_string(),
        reason: "missing user field".to_string(),
    })?;

    let rest = rest.trim_start();
    if !rest.starts_with('[') {
        return Err(LogforgeError::Parse {
            parser: "web_combined".to_string(),
            reason: "expected '[' before CLF timestamp".to_string(),
        });
    }
    let Some(close_br) = rest.find(']') else {
        return Err(LogforgeError::Parse {
            parser: "web_combined".to_string(),
            reason: "unclosed '[' in CLF timestamp".to_string(),
        });
    };
    let ts_str = &rest[1..close_br];
    let norm = normalize_timestamp(ts_str, ctx.source_tz, ctx.file_mtime, ctx.reference_now)?;

    let after_ts = rest[close_br + 1..].trim_start();
    let (req_str, after_req) = extract_quoted(after_ts).ok_or_else(|| LogforgeError::Parse {
        parser: "web_combined".to_string(),
        reason: "missing quoted HTTP request".to_string(),
    })?;

    let (status_tok, after_status) =
        next_ws_token(after_req).ok_or_else(|| LogforgeError::Parse {
            parser: "web_combined".to_string(),
            reason: "missing HTTP status code".to_string(),
        })?;
    let status_code: u16 = status_tok.parse().map_err(|_| LogforgeError::Parse {
        parser: "web_combined".to_string(),
        reason: format!("invalid HTTP status '{status_tok}'"),
    })?;
    let (bytes_tok, after_bytes) =
        next_ws_token(after_status).ok_or_else(|| LogforgeError::Parse {
            parser: "web_combined".to_string(),
            reason: "missing response size".to_string(),
        })?;

    let mut draft = empty_draft(line, ctx.reference_now);
    draft.event_ts = norm.utc;
    draft.original_ts = norm.original;
    draft.clock_skew_seconds = norm.clock_skew_seconds;
    draft.src_ip = Some(src_ip.to_string());
    if user_tok != "-" {
        draft.user = Some(user_tok.to_string());
    }
    draft.process = Some("http_access".to_string());

    let mut req_parts = req_str.split_whitespace();
    if let Some(method) = req_parts.next() {
        draft.action = Some(method.to_string());
    }
    if let Some(path) = req_parts.next() {
        draft
            .fields
            .insert("http_path".to_string(), Value::String(path.to_string()));
    }
    draft.fields.insert(
        "http_status".to_string(),
        Value::Number(serde_json::Number::from(status_code)),
    );
    if let Ok(b) = bytes_tok.parse::<u64>() {
        draft.fields.insert(
            "http_bytes".to_string(),
            Value::Number(serde_json::Number::from(b)),
        );
    }

    draft.outcome = Some(if status_code >= 400 {
        "failure".to_string()
    } else {
        "success".to_string()
    });
    draft.severity = if status_code >= 500 {
        Severity::High
    } else if status_code == 401 || status_code == 403 {
        Severity::Medium
    } else if status_code >= 400 {
        Severity::Low
    } else {
        Severity::Informational
    };

    if let Some((referer, after_ref)) = extract_quoted(after_bytes.trim_start()) {
        if referer != "-" {
            draft
                .fields
                .insert("http_referer".to_string(), Value::String(referer));
        }
        if let Some((ua, _)) = extract_quoted(after_ref.trim_start()) {
            if ua != "-" {
                draft
                    .fields
                    .insert("user_agent".to_string(), Value::String(ua));
            }
        }
    }

    draft.message = format!("{req_str} -> {status_code}");
    Ok(draft)
}

// -----------------------------------------------------------------------------
// 7. Key=Value Parser
// -----------------------------------------------------------------------------

fn parse_key_value_line(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let pairs = scan_kv_tokens(line);
    if pairs.is_empty() {
        return Err(LogforgeError::Parse {
            parser: "key_value".to_string(),
            reason: "no key=value pairs found".to_string(),
        });
    }
    let mut draft = empty_draft(line, ctx.reference_now);
    for (k, v) in &pairs {
        apply_kv_attr(k, v, &mut draft, ctx);
    }
    if draft.message.is_empty() {
        draft.message = line.to_string();
    }
    Ok(draft)
}

// -----------------------------------------------------------------------------
// Shared Helpers
// -----------------------------------------------------------------------------

fn empty_draft(raw_line: &str, now: DateTime<Utc>) -> ParsedEventDraft {
    ParsedEventDraft {
        event_ts: now,
        original_ts: String::new(),
        clock_skew_seconds: 0,
        host: None,
        user: None,
        src_ip: None,
        dst_ip: None,
        src_port: None,
        dst_port: None,
        action: None,
        outcome: None,
        process: None,
        severity: Severity::Informational,
        message: String::new(),
        fields: BTreeMap::new(),
        raw_line: raw_line.to_string(),
        redacted: false,
        redacted_fields: Vec::new(),
    }
}

fn parse_syslog_pri(s: &str) -> Option<(u8, &str)> {
    let rest = s.strip_prefix('<')?;
    let end = rest.find('>')?;
    if end == 0 || end > 3 {
        return None;
    }
    let pri: u8 = rest[..end].parse().ok()?;
    Some((pri, &rest[end + 1..]))
}

fn syslog_pri_severity(pri: u8) -> Severity {
    match pri & 0x07 {
        0..=2 => Severity::Critical,
        3 => Severity::High,
        4 => Severity::Medium,
        5 => Severity::Low,
        _ => Severity::Informational,
    }
}

fn map_numeric_severity_10(s: &str) -> Severity {
    if let Ok(n) = s.trim().parse::<u8>() {
        return match n {
            9..=u8::MAX => Severity::Critical,
            7..=8 => Severity::High,
            4..=6 => Severity::Medium,
            2..=3 => Severity::Low,
            _ => Severity::Informational,
        };
    }
    Severity::parse(s).unwrap_or(Severity::Informational)
}

fn split_unescaped_pipes(s: &str, splits: usize) -> Option<Vec<String>> {
    let mut parts = Vec::with_capacity(splits + 1);
    let mut cur = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if parts.len() == splits {
            cur.push(c);
            cur.extend(chars);
            parts.push(cur);
            return Some(parts);
        }
        if c == '\\' {
            if let Some(next) = chars.next() {
                cur.push(next);
            }
        } else if c == '|' {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    parts.push(cur);
    (parts.len() == splits + 1).then_some(parts)
}

fn next_ws_token(s: &str) -> Option<(&str, &str)> {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(idx) => Some((&trimmed[..idx], &trimmed[idx..])),
        None => Some((trimmed, "")),
    }
}

fn extract_quoted(s: &str) -> Option<(String, &str)> {
    let rest = s.strip_prefix('"')?;
    let mut out = String::new();
    let mut idx = 0;
    while idx < rest.len() {
        let ch = rest[idx..].chars().next()?;
        idx += ch.len_utf8();
        if ch == '\\' {
            if let Some(esc) = rest[idx..].chars().next() {
                idx += esc.len_utf8();
                out.push(esc);
            }
        } else if ch == '"' {
            return Some((out, &rest[idx..]));
        } else {
            out.push(ch);
        }
    }
    None
}

fn scan_kv_tokens(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-' | b'.'))
        {
            i += 1;
        }
        if i == key_start || i >= bytes.len() || bytes[i] != b'=' {
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }
        let key = s[key_start..i].to_string();
        i += 1; // skip '='
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'"' {
            if let Some((val, rem)) = extract_quoted(&s[i..]) {
                out.push((key, val));
                i = s.len() - rem.len();
            } else {
                break;
            }
        } else {
            let val_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let val = s[val_start..i].trim_end_matches([',', ';']).to_string();
            out.push((key, val));
        }
    }
    out
}

fn populate_kv_pairs(text: &str, draft: &mut ParsedEventDraft) {
    let dummy_ctx = ParseContext::new(draft.event_ts);
    for (k, v) in scan_kv_tokens(text) {
        apply_kv_attr(&k, &v, draft, &dummy_ctx);
    }
}

fn apply_kv_attr(key: &str, val: &str, draft: &mut ParsedEventDraft, ctx: &ParseContext) {
    match key.to_ascii_lowercase().as_str() {
        "ts" | "timestamp" | "devtime" => {
            if let Ok(norm) =
                normalize_timestamp(val, ctx.source_tz, ctx.file_mtime, ctx.reference_now)
            {
                draft.event_ts = norm.utc;
                draft.original_ts = norm.original;
                draft.clock_skew_seconds = norm.clock_skew_seconds;
            }
        }
        "host" | "dvc" | "dvchost" => draft.host = Some(val.to_string()),
        "user" | "suser" | "duser" | "usrname" => draft.user = Some(val.to_string()),
        "src" | "src_ip" | "srcip" => draft.src_ip = Some(val.to_string()),
        "dst" | "dst_ip" | "dstip" => draft.dst_ip = Some(val.to_string()),
        "spt" | "src_port" | "srcport" => draft.src_port = val.parse().ok(),
        "dpt" | "dst_port" | "dstport" => draft.dst_port = val.parse().ok(),
        "act" | "action" => draft.action = Some(val.to_string()),
        "outcome" | "result" => draft.outcome = Some(val.to_string()),
        "app" | "process" => draft.process = Some(val.to_string()),
        "sev" | "severity" => draft.severity = map_numeric_severity_10(val),
        "msg" | "message" => draft.message = val.to_string(),
        _ => {
            draft
                .fields
                .insert(key.to_string(), Value::String(val.to_string()));
        }
    }
}

/// Extracts common SSH / sudo / firewall attributes from unstructured syslog bodies.
fn extract_common_message_clues(msg: &str, draft: &mut ParsedEventDraft) {
    let lower = msg.to_ascii_lowercase();
    if lower.contains("failed password for ") {
        draft.action.get_or_insert_with(|| "ssh_login".to_string());
        draft.outcome.get_or_insert_with(|| "failure".to_string());
        if draft.severity < Severity::Medium {
            draft.severity = Severity::Medium;
        }
        let tokens: Vec<&str> = msg.split_whitespace().collect();
        for (idx, &t) in tokens.iter().enumerate() {
            if t == "for" {
                let candidate = if tokens.get(idx + 1) == Some(&"invalid")
                    && tokens.get(idx + 2) == Some(&"user")
                {
                    tokens.get(idx + 3).copied()
                } else {
                    tokens.get(idx + 1).copied()
                };
                if let Some(u) = candidate {
                    draft.user.get_or_insert_with(|| u.to_string());
                }
            }
            if t == "from" {
                if let Some(&ip) = tokens.get(idx + 1) {
                    draft.src_ip.get_or_insert_with(|| ip.to_string());
                }
            }
            if t == "port" {
                if let Some(p) = tokens.get(idx + 1).and_then(|s| s.parse::<u16>().ok()) {
                    draft.src_port.get_or_insert(p);
                }
            }
        }
    } else if lower.contains("accepted password for ") || lower.contains("accepted publickey for ")
    {
        draft.action.get_or_insert_with(|| "ssh_login".to_string());
        draft.outcome.get_or_insert_with(|| "success".to_string());
        let tokens: Vec<&str> = msg.split_whitespace().collect();
        for (idx, &t) in tokens.iter().enumerate() {
            if t == "for" {
                if let Some(&u) = tokens.get(idx + 1) {
                    draft.user.get_or_insert_with(|| u.to_string());
                }
            }
            if t == "from" {
                if let Some(&ip) = tokens.get(idx + 1) {
                    draft.src_ip.get_or_insert_with(|| ip.to_string());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect_format::detect_format;
    use chrono::TimeZone;

    #[test]
    fn all_seven_parsers_normalize_valid_lines_and_reject_malformed_without_panic() {
        let now = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let ctx = ParseContext::new(now);

        let samples = [
            (
                ParserKind::Rfc3164,
                "<34>Jun  1 11:59:00 bastion sshd[2210]: Failed password for root from 198.51.100.12 port 54321 ssh2",
            ),
            (
                ParserKind::Rfc5424,
                "<165>1 2026-06-01T11:59:10Z fw01 nftables 101 ID42 [meta sequenceId=\"1\"] action=deny src=203.0.113.4 dst=10.0.0.8 dpt=445",
            ),
            (
                ParserKind::JsonLines,
                "{\"ts\":\"2026-06-01T11:59:20Z\",\"host\":\"dc01\",\"user\":\"svc_backup\",\"src_ip\":\"10.1.2.3\",\"action\":\"logon\",\"outcome\":\"success\",\"severity\":\"low\"}",
            ),
            (
                ParserKind::Cef,
                "CEF:0|Acme|WAF|3.2|401|SQLi Blocked|9|src=198.51.100.99 dst=10.0.2.15 suser=anon act=block outcome=denied",
            ),
            (
                ParserKind::Leef,
                "LEEF:2.0|Acme|IDS|1.0|PortScan|\tsrc=198.51.100.77\tdst=10.0.2.20\tsev=8\tusrName=scanner",
            ),
            (
                ParserKind::WebCombined,
                "198.51.100.88 - alice [01/Jun/2026:11:59:30 +0000] \"GET /admin/login HTTP/1.1\" 401 320 \"-\" \"Mozilla/5.0\"",
            ),
            (
                ParserKind::KeyValue,
                "ts=2026-06-01T11:59:40Z host=vpn02 user=dana src_ip=203.0.113.90 action=auth outcome=failure severity=high",
            ),
        ];

        for (kind, line) in samples {
            let parsed = parse_and_normalize(kind, line, &ctx)
                .unwrap_or_else(|e| panic!("{}: {e}", kind.as_str()));
            assert!(!parsed.message.is_empty());
            let guess = detect_format(&[line]);
            assert_eq!(guess.parser, kind);
            assert!(guess.confidence >= 0.85);
        }

        // Hostile / truncated / malformed inputs must never panic
        let hostile = [
            "",
            "\0\0\u{ffff}<<<<>>>>",
            "<999>1 broken",
            "{\"unclosed\": [1, 2, ",
            "CEF:0|only|three",
            "LEEF:2.0|too|short",
            "1.2.3.4 - - [badts] \"GET /\" notanumber -",
            "just plain words without equals",
        ];
        for kind in ParserKind::ALL {
            for bad in hostile {
                let _ = parse_and_normalize(kind, bad, &ctx);
            }
        }
    }
}
