use super::*;
use crate::engine::compile_rule;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulePack {
    pub pack_name: String,
    pub version: String,
    pub rules: Vec<DetectionRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulePackDiff {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub unchanged: Vec<String>,
}

impl RulePack {
    pub fn validate(&self) -> Result<()> {
        if self.pack_name.trim().is_empty() {
            return Err(LogforgeError::validation(
                "rule_pack.pack_name",
                "pack_name cannot be empty",
                "Specify a non-empty pack_name.",
            ));
        }
        for r in &self.rules {
            let _ = compile_rule(r.clone(), PersistedRuleState::default())?;
        }
        Ok(())
    }

    pub fn diff_against(&self, existing: &[DetectionRule]) -> RulePackDiff {
        let mut added = Vec::new();
        let mut modified = Vec::new();
        let mut unchanged = Vec::new();

        for incoming in &self.rules {
            match existing.iter().find(|e| e.name == incoming.name) {
                None => added.push(incoming.name.clone()),
                Some(cur) => {
                    if cur.logic == incoming.logic
                        && cur.severity == incoming.severity
                        && cur.description == incoming.description
                    {
                        unchanged.push(incoming.name.clone());
                    } else {
                        modified.push(incoming.name.clone());
                    }
                }
            }
        }
        RulePackDiff {
            added,
            modified,
            unchanged,
        }
    }
}

pub fn starter_rule_pack(now: DateTime<Utc>) -> RulePack {
    RulePack {
        pack_name: "logforge-starter-pack".to_string(),
        version: "1.0.0".to_string(),
        rules: vec![
            DetectionRule {
                id: 0,
                name: "SSH Brute Force by Source IP".to_string(),
                description: "Detects 5 or more failed SSH logins from one source IP within 2 minutes."
                    .to_string(),
                severity: Severity::High,
                logic: RuleKind::Threshold {
                    query: "action:ssh_login AND outcome:failure".to_string(),
                    group_key: Some("src_ip".to_string()),
                    threshold: 5,
                    window_seconds: 120,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: vec!["ssh".to_string(), "auth".to_string()],
                attack_techniques: vec!["T1110".to_string(), "T1110.001".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "SSH Failure Followed by Success".to_string(),
                description: "Detects an SSH login failure followed by a successful login from the same source IP within 10 minutes."
                    .to_string(),
                severity: Severity::Critical,
                logic: RuleKind::Sequence {
                    steps: vec![
                        "action:ssh_login AND outcome:failure".to_string(),
                        "action:ssh_login AND outcome:success".to_string(),
                    ],
                    group_key: "src_ip".to_string(),
                    window_seconds: 600,
                },
                suppression_seconds: 600,
                enabled: true,
                tags: vec!["ssh".to_string(), "compromise".to_string()],
                attack_techniques: vec!["T1110".to_string(), "T1078".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "Windows Account Logon Failure Burst".to_string(),
                description: "Detects repeated Windows-style JSON logon failures (Event 4625 / outcome:failure) for one user."
                    .to_string(),
                severity: Severity::High,
                logic: RuleKind::Threshold {
                    query: "action:logon AND outcome:failure".to_string(),
                    group_key: Some("user".to_string()),
                    threshold: 5,
                    window_seconds: 180,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: vec!["windows".to_string(), "auth".to_string()],
                attack_techniques: vec!["T1110.003".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "Web Path Traversal Probe".to_string(),
                description: "Detects directory traversal sequences in HTTP requests."
                    .to_string(),
                severity: Severity::High,
                logic: RuleKind::Threshold {
                    query: "process:http_access AND fields.http_path:*../*".to_string(),
                    group_key: Some("src_ip".to_string()),
                    threshold: 1,
                    window_seconds: 60,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: vec!["web".to_string(), "traversal".to_string()],
                attack_techniques: vec!["T1190".to_string(), "T1083".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "Web Scanner 404 Burst".to_string(),
                description: "Detects rapid HTTP 404 responses from one source IP indicating path discovery."
                    .to_string(),
                severity: Severity::Medium,
                logic: RuleKind::Threshold {
                    query: "process:http_access AND fields.http_status:404".to_string(),
                    group_key: Some("src_ip".to_string()),
                    threshold: 8,
                    window_seconds: 60,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: vec!["web".to_string(), "scan".to_string()],
                attack_techniques: vec!["T1595.002".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "Firewall Deny Spike".to_string(),
                description: "Detects blocked network probes from a single source IP."
                    .to_string(),
                severity: Severity::Medium,
                logic: RuleKind::Threshold {
                    query: "action:deny OR outcome:denied".to_string(),
                    group_key: Some("src_ip".to_string()),
                    threshold: 10,
                    window_seconds: 120,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: vec!["firewall".to_string(), "network".to_string()],
                attack_techniques: vec!["T1046".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "Privilege Escalation Command".to_string(),
                description: "Detects privilege elevation events via sudo or group membership changes."
                    .to_string(),
                severity: Severity::High,
                logic: RuleKind::Threshold {
                    query: "action:privilege_escalation OR process:sudo".to_string(),
                    group_key: Some("user".to_string()),
                    threshold: 1,
                    window_seconds: 60,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: vec!["privilege".to_string()],
                attack_techniques: vec!["T1548.003".to_string(), "T1098".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
            DetectionRule {
                id: 0,
                name: "Lateral Movement Multi-Host User".to_string(),
                description: "Detects a single user authenticating across 3 or more distinct hosts within 10 minutes."
                    .to_string(),
                severity: Severity::Critical,
                logic: RuleKind::DistinctCount {
                    query: "outcome:success AND exists:user AND exists:host".to_string(),
                    group_key: "user".to_string(),
                    distinct_field: "host".to_string(),
                    threshold: 3,
                    window_seconds: 600,
                },
                suppression_seconds: 600,
                enabled: true,
                tags: vec!["lateral_movement".to_string()],
                attack_techniques: vec!["T1021".to_string(), "T1078".to_string()],
                author: "Sonix Devs".to_string(),
                version: 1,
                is_demo: false,
                updated_at: now,
            },
        ],
    }
}

pub fn compute_attack_coverage(rules: &[DetectionRule]) -> Vec<(String, Vec<String>)> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rule in rules.iter().filter(|r| r.enabled) {
        for tech in &rule.attack_techniques {
            map.entry(tech.clone()).or_default().push(rule.name.clone());
        }
    }
    map.into_iter().collect()
}
