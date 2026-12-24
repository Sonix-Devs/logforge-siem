use super::*;

pub(crate) fn empty_draft(raw_line: &str, now: DateTime<Utc>) -> ParsedEventDraft {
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

pub(crate) fn parse_syslog_pri(s: &str) -> Option<(u8, &str)> {
    let rest = s.strip_prefix('<')?;
    let end = rest.find('>')?;
    if end == 0 || end > 3 {
        return None;
    }
    let pri: u8 = rest[..end].parse().ok()?;
    Some((pri, &rest[end + 1..]))
}

pub(crate) fn syslog_pri_severity(pri: u8) -> Severity {
    match pri & 0x07 {
        0..=2 => Severity::Critical,
        3 => Severity::High,
        4 => Severity::Medium,
        5 => Severity::Low,
        _ => Severity::Informational,
    }
}

pub(crate) fn map_numeric_severity_10(s: &str) -> Severity {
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

pub(crate) fn split_unescaped_pipes(s: &str, splits: usize) -> Option<Vec<String>> {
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

pub(crate) fn next_ws_token(s: &str) -> Option<(&str, &str)> {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(idx) => Some((&trimmed[..idx], &trimmed[idx..])),
        None => Some((trimmed, "")),
    }
}

pub(crate) fn extract_quoted(s: &str) -> Option<(String, &str)> {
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

pub(crate) fn scan_kv_tokens(s: &str) -> Vec<(String, String)> {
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
        i += 1;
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

pub(crate) fn populate_kv_pairs(text: &str, draft: &mut ParsedEventDraft) {
    let dummy_ctx = ParseContext::new(draft.event_ts);
    for (k, v) in scan_kv_tokens(text) {
        apply_kv_attr(&k, &v, draft, &dummy_ctx);
    }
}

pub(crate) fn apply_kv_attr(
    key: &str,
    val: &str,
    draft: &mut ParsedEventDraft,
    ctx: &ParseContext,
) {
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

pub(crate) fn extract_common_message_clues(msg: &str, draft: &mut ParsedEventDraft) {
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
