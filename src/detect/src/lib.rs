use chrono::{DateTime, Utc};
use logforge_core::{DetectionRule, LogforgeError, NormalizedEvent, Result, RuleKind, Severity};
use logforge_query::{event_field_str, matches_event, parse_query, Expr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiredDetection {
    pub rule_id: i64,
    pub rule_name: String,
    pub group_key: String,
    pub severity: Severity,
    pub suppression_seconds: i64,
    pub event_ids: Vec<i64>,
    pub fired_at: DateTime<Utc>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedRuleState {
    pub buckets: BTreeMap<String, Vec<(i64, i64)>>,
    pub sequences: BTreeMap<String, (usize, i64, Vec<i64>)>,
    pub seen_values: BTreeMap<String, BTreeSet<String>>,
    pub distinct_windows: BTreeMap<String, Vec<(i64, i64, String)>>,
    pub last_seen_by_key: BTreeMap<String, i64>,
    pub last_fired_epoch: BTreeMap<String, i64>,
}

mod engine;
mod packs;

pub use engine::{dry_run_rule, CorrelationEngine};
pub use packs::{compute_attack_coverage, starter_rule_pack, RulePack, RulePackDiff};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn sample_event(
        id: i64,
        ts: DateTime<Utc>,
        src_ip: &str,
        action: &str,
        outcome: &str,
    ) -> NormalizedEvent {
        NormalizedEvent {
            id,
            source_id: 1,
            event_ts: ts,
            ingested_at: ts,
            original_ts: ts.to_rfc3339(),
            host: Some("srv01".to_string()),
            user: Some("admin".to_string()),
            src_ip: Some(src_ip.to_string()),
            dst_ip: None,
            src_port: None,
            dst_port: None,
            action: Some(action.to_string()),
            outcome: Some(outcome.to_string()),
            process: Some("sshd".to_string()),
            severity: Severity::Medium,
            message: format!("{action} {outcome}"),
            fields: BTreeMap::new(),
            raw_line: String::new(),
            redacted: false,
            redacted_fields: Vec::new(),
            dedup_hash: format!("h-{id}"),
            duplicate_count: 0,
            is_demo: false,
        }
    }

    #[test]
    fn threshold_fires_once_per_burst_and_again_after_window_passes() {
        let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let rule = DetectionRule {
            id: 1,
            name: "SSH Burst".to_string(),
            description: String::new(),
            severity: Severity::High,
            logic: RuleKind::Threshold {
                query: "action:ssh_login AND outcome:failure".to_string(),
                group_key: Some("src_ip".to_string()),
                threshold: 5,
                window_seconds: 120,
            },
            suppression_seconds: 120,
            enabled: true,
            tags: Vec::new(),
            attack_techniques: Vec::new(),
            author: "test".to_string(),
            version: 1,
            is_demo: false,
            updated_at: t0,
        };

        let mut engine = CorrelationEngine::new();
        engine.load_rules(&[rule], &BTreeMap::new()).unwrap();

        let mut firings = 0;
        for i in 0..8 {
            let ev = sample_event(
                i + 1,
                t0 + Duration::seconds(i * 5),
                "198.51.100.50",
                "ssh_login",
                "failure",
            );
            firings += engine.evaluate_event(&ev).len();
        }
        assert_eq!(firings, 1, "must fire exactly once during burst");

        let after = t0 + Duration::seconds(200);
        let mut second_firings = 0;
        for i in 0..5 {
            let ev = sample_event(
                100 + i,
                after + Duration::seconds(i * 5),
                "198.51.100.50",
                "ssh_login",
                "failure",
            );
            second_firings += engine.evaluate_event(&ev).len();
        }
        assert_eq!(second_firings, 1, "must fire again after window passes");
    }

    #[test]
    fn sequence_fires_only_in_order_and_survives_simulated_restart() {
        let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let rule = DetectionRule {
            id: 2,
            name: "Fail then Success".to_string(),
            description: String::new(),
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
            tags: Vec::new(),
            attack_techniques: Vec::new(),
            author: "test".to_string(),
            version: 1,
            is_demo: false,
            updated_at: t0,
        };

        let mut engine1 = CorrelationEngine::new();
        engine1
            .load_rules(std::slice::from_ref(&rule), &BTreeMap::new())
            .unwrap();

        assert!(engine1
            .evaluate_event(&sample_event(1, t0, "203.0.113.7", "ssh_login", "success"))
            .is_empty());

        assert!(engine1
            .evaluate_event(&sample_event(
                2,
                t0 + Duration::seconds(10),
                "203.0.113.7",
                "ssh_login",
                "failure"
            ))
            .is_empty());

        let snapshot = engine1.export_states();
        drop(engine1);

        let mut engine2 = CorrelationEngine::new();
        engine2.load_rules(&[rule], &snapshot).unwrap();

        let hits = engine2.evaluate_event(&sample_event(
            3,
            t0 + Duration::seconds(90),
            "203.0.113.7",
            "ssh_login",
            "success",
        ));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].event_ids, vec![2, 3]);
    }
}
