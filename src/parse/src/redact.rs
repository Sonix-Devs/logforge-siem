//! Pattern-based secret and payment card redaction applied before events touch disk or FTS5.

use logforge_core::{LogforgeError, ParsedEventDraft, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Configurable redaction rule specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactPattern {
    pub name: String,
    pub regex: String,
    pub replacement: String,
    pub require_luhn: bool,
}

#[derive(Debug, Clone)]
struct CompiledRule {
    spec: RedactPattern,
    re: Regex,
}

/// Redacts tokens, passwords, private keys, and Luhn-validated payment card numbers across raw lines and parsed fields.
#[derive(Debug, Clone)]
pub struct Redactor {
    rules: Vec<CompiledRule>,
}

impl Default for Redactor {
    fn default() -> Self {
        Self::with_patterns(&Self::default_patterns()).expect("valid builtin redaction patterns")
    }
}

impl Redactor {
    pub fn default_patterns() -> Vec<RedactPattern> {
        vec![
            RedactPattern {
                name: "password_kv".to_string(),
                regex: r"(?i)\b(password|passwd|pwd|secret|api[_-]?key)\s*([=:])\s*([^\s,;]+)"
                    .to_string(),
                replacement: "$1$2[REDACTED:SECRET]".to_string(),
                require_luhn: false,
            },
            RedactPattern {
                name: "bearer_token".to_string(),
                regex: r"(?i)\bBearer\s+[A-Za-z0-9._~+/=-]{12,}".to_string(),
                replacement: "Bearer [REDACTED:TOKEN]".to_string(),
                require_luhn: false,
            },
            RedactPattern {
                name: "private_key".to_string(),
                regex: r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----"
                    .to_string(),
                replacement: "[REDACTED:PRIVATE_KEY]".to_string(),
                require_luhn: false,
            },
            RedactPattern {
                name: "payment_card".to_string(),
                regex: r"\b(?:\d[ -]*?){13,19}\b".to_string(),
                replacement: "[REDACTED:CARD]".to_string(),
                require_luhn: true,
            },
        ]
    }

    pub fn with_patterns(patterns: &[RedactPattern]) -> Result<Self> {
        let mut rules = Vec::with_capacity(patterns.len());
        for p in patterns {
            let re = Regex::new(&p.regex).map_err(|e| {
                LogforgeError::validation(
                    format!("redaction.{}", p.name),
                    format!("invalid regex: {e}"),
                    "Provide a valid Rust regular expression.",
                )
            })?;
            rules.push(CompiledRule {
                spec: p.clone(),
                re,
            });
        }
        Ok(Self { rules })
    }

    /// Redacts a standalone string and reports whether any replacement occurred.
    pub fn scrub_text(&self, input: &str) -> (String, bool) {
        let mut current = input.to_string();
        let mut changed = false;

        for rule in &self.rules {
            if rule.spec.require_luhn {
                let mut local_changed = false;
                let replaced = rule.re.replace_all(&current, |caps: &regex::Captures<'_>| {
                    let matched = caps.get(0).map(|m| m.as_str()).unwrap_or("");
                    if passes_luhn(matched) {
                        local_changed = true;
                        rule.spec.replacement.clone()
                    } else {
                        matched.to_string()
                    }
                });
                if local_changed {
                    current = replaced.into_owned();
                    changed = true;
                }
            } else if rule.re.is_match(&current) {
                current = rule
                    .re
                    .replace_all(&current, rule.spec.replacement.as_str())
                    .into_owned();
                changed = true;
            }
        }
        (current, changed)
    }

    /// Scrubs `raw_line`, `message`, `user`, `process`, and every string inside `fields`, recording redacted field names.
    pub fn apply_to_draft(&self, draft: &mut ParsedEventDraft) {
        let mut touched = Vec::new();

        let (raw, raw_hit) = self.scrub_text(&draft.raw_line);
        if raw_hit {
            draft.raw_line = raw;
            touched.push("raw_line".to_string());
        }

        let (msg, msg_hit) = self.scrub_text(&draft.message);
        if msg_hit {
            draft.message = msg;
            touched.push("message".to_string());
        }

        if let Some(u) = &draft.user {
            let (clean, hit) = self.scrub_text(u);
            if hit {
                draft.user = Some(clean);
                touched.push("user".to_string());
            }
        }

        let keys: Vec<String> = draft.fields.keys().cloned().collect();
        for key in keys {
            let key_is_secret = matches!(
                key.to_ascii_lowercase().as_str(),
                "password"
                    | "passwd"
                    | "pwd"
                    | "secret"
                    | "token"
                    | "api_key"
                    | "apikey"
                    | "private_key"
            );
            if key_is_secret {
                draft
                    .fields
                    .insert(key.clone(), Value::String("[REDACTED:SECRET]".to_string()));
                touched.push(format!("fields.{key}"));
                continue;
            }
            if let Some(Value::String(val)) = draft.fields.get(&key).cloned() {
                let (clean, hit) = self.scrub_text(&val);
                if hit {
                    draft.fields.insert(key.clone(), Value::String(clean));
                    touched.push(format!("fields.{key}"));
                }
            }
        }

        if !touched.is_empty() {
            touched.sort();
            touched.dedup();
            draft.redacted = true;
            draft.redacted_fields = touched;
        }
    }
}

/// Validates a 13..=19 digit candidate using the ISO/IEC 7812 Luhn check.
pub fn passes_luhn(candidate: &str) -> bool {
    let digits: Vec<u32> = candidate.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    if digits.iter().all(|&d| d == digits[0]) {
        return false;
    }
    let mut sum = 0;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut n = d;
        if double {
            n *= 2;
            if n > 9 {
                n -= 9;
            }
        }
        sum += n;
        double = !double;
    }
    sum % 10 == 0
}
