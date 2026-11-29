use super::*;

pub(crate) fn parse_cef(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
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

pub(crate) fn parse_leef(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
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

pub(crate) fn parse_web_combined(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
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

pub(crate) fn parse_key_value_line(line: &str, ctx: &ParseContext) -> Result<ParsedEventDraft> {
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
