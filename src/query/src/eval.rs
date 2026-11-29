use super::*;

pub fn matches_event(expr: &Expr, event: &NormalizedEvent, now: DateTime<Utc>) -> bool {
    match expr {
        Expr::MatchAll => true,
        Expr::And(a, b) => matches_event(a, event, now) && matches_event(b, event, now),
        Expr::Or(a, b) => matches_event(a, event, now) || matches_event(b, event, now),
        Expr::Not(inner) => !matches_event(inner, event, now),
        Expr::Exists(field) => event_field_str(event, field).is_some(),
        Expr::FieldOp {
            field, op, value, ..
        } => match_field_op(event, field, *op, value, now),
        Expr::FieldRange {
            field, low, high, ..
        } => {
            match_field_op(event, field, CompareOp::Ge, low, now)
                && match_field_op(event, field, CompareOp::Le, high, now)
        }
        Expr::FreeText(needle) => {
            let n = needle.trim_end_matches('*').to_ascii_lowercase();
            event.message.to_ascii_lowercase().contains(&n)
                || event
                    .host
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
                || event
                    .user
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
                || event
                    .action
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
                || event
                    .process
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
        }
    }
}

pub fn event_field_str(event: &NormalizedEvent, field: &str) -> Option<String> {
    match field {
        "host" => event.host.clone(),
        "user" => event.user.clone(),
        "src_ip" => event.src_ip.clone(),
        "dst_ip" => event.dst_ip.clone(),
        "src_port" => event.src_port.map(|p| p.to_string()),
        "dst_port" => event.dst_port.map(|p| p.to_string()),
        "action" => event.action.clone(),
        "outcome" => event.outcome.clone(),
        "process" => event.process.clone(),
        "severity" => Some(event.severity.as_str().to_string()),
        "message" => Some(event.message.clone()),
        "source_id" => Some(event.source_id.to_string()),
        "redacted" => Some(event.redacted.to_string()),
        "demo" => Some(event.is_demo.to_string()),
        other => {
            let key = other.strip_prefix("fields.")?;
            let val = event.fields.get(key)?;
            match val {
                serde_json::Value::Null => None,
                serde_json::Value::String(s) => Some(s.clone()),
                other_val => Some(other_val.to_string()),
            }
        }
    }
}

fn match_field_op(
    event: &NormalizedEvent,
    field: &str,
    op: CompareOp,
    value: &str,
    now: DateTime<Utc>,
) -> bool {
    if field == "ts" {
        let Ok(target) = parse_time_expr(value, now, chrono_tz::UTC, 0) else {
            return false;
        };
        return cmp_ord(event.event_ts.timestamp(), target.timestamp(), op);
    }
    if matches!(field, "src_port" | "dst_port" | "source_id") {
        let Some(actual_str) = event_field_str(event, field) else {
            return false;
        };
        let (Ok(actual), Ok(expected)) = (actual_str.parse::<i64>(), value.parse::<i64>()) else {
            return false;
        };
        return cmp_ord(actual, expected, op);
    }
    if matches!(field, "src_ip" | "dst_ip") && op == CompareOp::Eq && value.contains('/') {
        let Some(ip_str) = event_field_str(event, field) else {
            return false;
        };
        return ip_matches_cidr(&ip_str, value);
    }
    let Some(actual) = event_field_str(event, field) else {
        return false;
    };
    if op == CompareOp::Eq && value.contains('*') {
        return wildcard_match(&actual, value);
    }
    let expected = if field == "severity" {
        logforge_core::Severity::parse(value)
            .map(|s| s.as_str().to_string())
            .unwrap_or_else(|| value.to_ascii_lowercase())
    } else {
        value.to_string()
    };
    cmp_ord(actual.as_str(), expected.as_str(), op)
}

fn cmp_ord<T: Ord>(a: T, b: T, op: CompareOp) -> bool {
    match op {
        CompareOp::Eq => a == b,
        CompareOp::Gt => a > b,
        CompareOp::Ge => a >= b,
        CompareOp::Lt => a < b,
        CompareOp::Le => a <= b,
    }
}

pub fn ip_matches_cidr(ip_text: &str, cidr_text: &str) -> bool {
    let (Ok(ip), Ok(net)) = (ip_text.parse::<IpAddr>(), cidr_text.parse::<IpNet>()) else {
        return false;
    };
    net.contains(&ip)
}

fn wildcard_match(text: &str, pattern: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return text == pattern;
    }
    let mut remainder = text;
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx == 0 && !pattern.starts_with('*') {
            if let Some(rest) = remainder.strip_prefix(part) {
                remainder = rest;
                continue;
            }
            return false;
        }
        if idx == parts.len() - 1 && !pattern.ends_with('*') {
            return remainder.ends_with(part);
        }
        if let Some(found) = remainder.find(part) {
            remainder = &remainder[found + part.len()..];
        } else {
            return false;
        }
    }
    true
}

pub fn suggest_completions(partial: &str) -> Vec<String> {
    const FIELDS: &[&str] = &[
        "host:",
        "user:",
        "src_ip:",
        "dst_ip:",
        "src_port:",
        "dst_port:",
        "action:",
        "outcome:",
        "process:",
        "severity:",
        "message:",
        "ts>=",
        "exists:",
        "redacted:",
    ];
    let token = partial
        .rsplit_once(char::is_whitespace)
        .map(|(_, tail)| tail)
        .unwrap_or(partial);

    if let Some(sev_prefix) = token.strip_prefix("severity:") {
        return ["critical", "high", "medium", "low", "informational"]
            .into_iter()
            .filter(|s| s.starts_with(&sev_prefix.to_ascii_lowercase()))
            .map(|s| format!("severity:{s}"))
            .collect();
    }

    FIELDS
        .iter()
        .filter(|f| f.starts_with(&token.to_ascii_lowercase()))
        .map(|f| (*f).to_string())
        .collect()
}
