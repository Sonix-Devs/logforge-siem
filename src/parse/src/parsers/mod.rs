use crate::enrich::LocalEnricher;
use crate::redact::Redactor;
use crate::timestamp::normalize_timestamp;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use logforge_core::{FieldMapping, LogforgeError, ParsedEventDraft, ParserKind, Result, Severity};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

mod helpers;
mod structured;
mod vendor;

use helpers::*;
use structured::*;
use vendor::*;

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
