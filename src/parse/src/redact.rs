use logforge_core::{LogforgeError, ParsedEventDraft, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

#[derive(Debug, Clone)]
pub struct Redactor {
    rules: Vec<CompiledRule>,
}

pub const MAX_PATTERN_BYTES: usize = 4 * 1024;
pub const MAX_PATTERNS: usize = 64;
pub const REGEX_SIZE_LIMIT: usize = 4 * 1024 * 1024;

impl Default for Redactor {
    fn default() -> Self {
        let patterns = Self::default_patterns();
        Self::with_patterns(&patterns).unwrap_or_else(|_| Self {
            rules: compile_builtin_rules(),
        })
    }
}

fn compile_builtin_rules() -> Vec<CompiledRule> {
    Redactor::default_patterns()
        .into_iter()
        .filter_map(|spec| {
            Regex::new(&spec.regex)
                .ok()
                .map(|re| CompiledRule { spec, re })
        })
        .collect()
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
        if patterns.len() > MAX_PATTERNS {
            return Err(LogforgeError::validation(
                "redaction",
                format!(
                    "{} patterns, more than the {MAX_PATTERNS} allowed",
                    patterns.len()
                ),
                "Remove the patterns you do not need.",
            ));
        }
        let mut rules = Vec::with_capacity(patterns.len());
        for p in patterns {
            if p.regex.len() > MAX_PATTERN_BYTES {
                return Err(LogforgeError::validation(
                    format!("redaction.{}", p.name),
                    format!(
                        "pattern is {} bytes, over the {MAX_PATTERN_BYTES} limit",
                        p.regex.len()
                    ),
                    "Shorten the pattern.",
                ));
            }
            let re = regex::RegexBuilder::new(&p.regex)
                .size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map_err(|e| {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(name: &str, regex: &str) -> RedactPattern {
        RedactPattern {
            name: name.to_string(),
            regex: regex.to_string(),
            replacement: "[X]".to_string(),
            require_luhn: false,
        }
    }

    #[test]
    fn the_default_redactor_never_panics_and_keeps_its_builtin_rules() {
        let redactor = Redactor::default();
        let (scrubbed, changed) = redactor.scrub_text("password=hunter2 rest");
        assert!(changed);
        assert!(!scrubbed.contains("hunter2"));
    }

    #[test]
    fn too_many_patterns_are_rejected() {
        let patterns: Vec<RedactPattern> = (0..=MAX_PATTERNS)
            .map(|index| pattern(&format!("p{index}"), "a+"))
            .collect();
        let error = Redactor::with_patterns(&patterns).unwrap_err();
        assert!(error.to_string().contains("patterns"));
    }

    #[test]
    fn an_oversized_pattern_is_rejected_before_it_is_compiled() {
        let huge = "a".repeat(MAX_PATTERN_BYTES + 1);
        let error = Redactor::with_patterns(&[pattern("huge", &huge)]).unwrap_err();
        assert!(error.to_string().contains("bytes"));
    }

    #[test]
    fn an_invalid_pattern_reports_which_one_failed() {
        let error = Redactor::with_patterns(&[pattern("broken", "([")]).unwrap_err();
        assert!(error.to_string().contains("broken"));
    }

    #[test]
    fn a_card_number_needs_a_valid_luhn_check() {
        let redactor = Redactor::default();
        let (not_a_card, changed) = redactor.scrub_text("order 1234 5678 9012 3456 shipped");
        assert!(!changed, "an invalid number was redacted: {not_a_card}");
        let (card, changed) = redactor.scrub_text("card 4111 1111 1111 1111 used");
        assert!(changed);
        assert!(card.contains("[REDACTED:CARD]"));
    }
}
