use super::*;

pub(crate) fn parse_json_line(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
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

pub(crate) fn parse_rfc5424(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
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

pub(crate) fn parse_rfc3164(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
    let mut draft = empty_draft(line, ctx.reference_now);
    let rest = if let Some((pri, r)) = parse_syslog_pri(line) {
        draft.severity = syslog_pri_severity(pri);
        r
    } else {
        line
    };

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
