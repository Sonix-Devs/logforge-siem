//! Detection engine, persisted correlation state machines, rule packs, dry-run rule tester, and ATT&CK coverage.

use chrono::{DateTime, Utc};
use logforge_core::{DetectionRule, LogforgeError, NormalizedEvent, Result, RuleKind, Severity};
use logforge_query::{event_field_str, matches_event, parse_query, Expr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Candidate alert emitted when a detection rule fires.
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

/// Persisted correlation window state serialized into `rule_state.state_json` so restarts never lose open windows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedRuleState {
    /// group_key -> Vec<(event_ts_epoch, event_id)>
    pub buckets: BTreeMap<String, Vec<(i64, i64)>>,
    /// group_key -> (next_step_idx, started_epoch, matched_event_ids)
    pub sequences: BTreeMap<String, (usize, i64, Vec<i64>)>,
    /// scope_key -> seen values for FirstSeen
    pub seen_values: BTreeMap<String, BTreeSet<String>>,
    /// group_key -> Vec<(event_ts_epoch, event_id, distinct_val)>
    pub distinct_windows: BTreeMap<String, Vec<(i64, i64, String)>>,
    /// group_key -> last_seen_epoch for Absence rules
    pub last_seen_by_key: BTreeMap<String, i64>,
    /// group_key -> last_fired_epoch (tracks per-window firing cooldown)
    pub last_fired_epoch: BTreeMap<String, i64>,
}

struct CompiledDetection {
    rule: DetectionRule,
    primary_expr: Option<Expr>,
    step_exprs: Vec<Expr>,
    state: PersistedRuleState,
}

/// Stateful correlation engine across all six rule types.
pub struct CorrelationEngine {
    rules: BTreeMap<i64, CompiledDetection>,
}

impl Default for CorrelationEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CorrelationEngine {
    pub fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
        }
    }

    /// Loads enabled rules and restores any persisted `rule_state` JSON snapshots.
    pub fn load_rules(
        &mut self,
        rules: &[DetectionRule],
        persisted_states: &BTreeMap<i64, String>,
    ) -> Result<()> {
        self.rules.clear();
        for rule in rules.iter().filter(|r| r.enabled) {
            let state = persisted_states
                .get(&rule.id)
                .and_then(|s| serde_json::from_str::<PersistedRuleState>(s).ok())
                .unwrap_or_default();
            let compiled = compile_rule(rule.clone(), state)?;
            self.rules.insert(rule.id, compiled);
        }
        Ok(())
    }

    /// Exports current in-memory correlation windows as JSON per `rule_id` for database persistence.
    pub fn export_states(&self) -> BTreeMap<i64, String> {
        let mut out = BTreeMap::new();
        for (id, comp) in &self.rules {
            if let Ok(json) = serde_json::to_string(&comp.state) {
                out.insert(*id, json);
            }
        }
        out
    }

    /// Evaluates a newly ingested event against every active rule in chronological order.
    pub fn evaluate_event(&mut self, event: &NormalizedEvent) -> Vec<FiredDetection> {
        let mut fired = Vec::new();
        for comp in self.rules.values_mut() {
            if let Some(hit) = evaluate_single(comp, event) {
                fired.push(hit);
            }
        }
        fired
    }

    /// Checks absence rules at clock instant `now` to detect sources or hosts that went quiet.
    pub fn check_absences(&mut self, now: DateTime<Utc>) -> Vec<FiredDetection> {
        let mut out = Vec::new();
        let now_epoch = now.timestamp();

        for comp in self.rules.values_mut() {
            let RuleKind::Absence {
                max_silence_seconds,
                ..
            } = &comp.rule.logic
            else {
                continue;
            };

            let silence_limit = (*max_silence_seconds).max(1);
            let keys: Vec<(String, i64)> = comp
                .state
                .last_seen_by_key
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();

            for (key, last_epoch) in keys {
                if now_epoch - last_epoch >= silence_limit {
                    let cooled_down = comp
                        .state
                        .last_fired_epoch
                        .get(&key)
                        .is_none_or(|&last_fire| now_epoch - last_fire >= silence_limit);
                    if cooled_down {
                        comp.state.last_fired_epoch.insert(key.clone(), now_epoch);
                        out.push(FiredDetection {
                            rule_id: comp.rule.id,
                            rule_name: comp.rule.name.clone(),
                            group_key: key.clone(),
                            severity: comp.rule.severity,
                            suppression_seconds: comp.rule.suppression_seconds,
                            event_ids: Vec::new(),
                            fired_at: now,
                            reason: format!(
                                "'{}' silent for {}s (threshold {}s)",
                                key,
                                now_epoch - last_epoch,
                                silence_limit
                            ),
                        });
                    }
                }
            }
        }
        out
    }
}

fn compile_rule(rule: DetectionRule, state: PersistedRuleState) -> Result<CompiledDetection> {
    match &rule.logic {
        RuleKind::Threshold { query, .. }
        | RuleKind::RateChange { query, .. }
        | RuleKind::FirstSeen { query, .. }
        | RuleKind::Absence { query, .. }
        | RuleKind::DistinctCount { query, .. } => {
            let expr = parse_query(query)?;
            Ok(CompiledDetection {
                rule,
                primary_expr: Some(expr),
                step_exprs: Vec::new(),
                state,
            })
        }
        RuleKind::Sequence { steps, .. } => {
            if steps.len() < 2 {
                return Err(LogforgeError::validation(
                    "rule.steps",
                    "sequence rule requires at least 2 steps",
                    "Provide at least two ordered step queries.",
                ));
            }
            let mut step_exprs = Vec::with_capacity(steps.len());
            for s in steps {
                step_exprs.push(parse_query(s)?);
            }
            Ok(CompiledDetection {
                rule,
                primary_expr: None,
                step_exprs,
                state,
            })
        }
    }
}

fn resolve_key(event: &NormalizedEvent, key_field: Option<&str>) -> String {
    match key_field {
        Some(f) => event_field_str(event, f).unwrap_or_else(|| "(missing)".to_string()),
        None => "global".to_string(),
    }
}

fn evaluate_single(
    comp: &mut CompiledDetection,
    event: &NormalizedEvent,
) -> Option<FiredDetection> {
    let ev_epoch = event.event_ts.timestamp();
    match &comp.rule.logic {
        RuleKind::Threshold {
            group_key,
            threshold,
            window_seconds,
            ..
        } => {
            let expr = comp.primary_expr.as_ref()?;
            if !matches_event(expr, event, event.event_ts) {
                return None;
            }
            let key = resolve_key(event, group_key.as_deref());
            let win = (*window_seconds).max(1);
            let cutoff = ev_epoch - win;

            let entries = comp.state.buckets.entry(key.clone()).or_default();
            entries.retain(|(ts, _)| *ts > cutoff);
            entries.push((ev_epoch, event.id));

            let cooled_down = comp
                .state
                .last_fired_epoch
                .get(&key)
                .is_none_or(|&last_fire| ev_epoch - last_fire >= win);

            if entries.len() >= *threshold as usize && cooled_down {
                let ids: Vec<i64> = entries.iter().map(|(_, id)| *id).collect();
                comp.state.last_fired_epoch.insert(key.clone(), ev_epoch);
                return Some(FiredDetection {
                    rule_id: comp.rule.id,
                    rule_name: comp.rule.name.clone(),
                    group_key: key.clone(),
                    severity: comp.rule.severity,
                    suppression_seconds: comp.rule.suppression_seconds,
                    event_ids: ids,
                    fired_at: event.event_ts,
                    reason: format!(
                        "{} matching events for '{}' within {}s (threshold {})",
                        entries.len(),
                        key,
                        win,
                        threshold
                    ),
                });
            }
            None
        }

        RuleKind::Sequence {
            group_key,
            window_seconds,
            ..
        } => {
            let Some(key) = event_field_str(event, group_key) else {
                return None;
            };
            let win = (*window_seconds).max(1);

            // Expire stale partial sequence if window elapsed
            if let Some((_, started, _)) = comp.state.sequences.get(&key) {
                if ev_epoch - *started > win {
                    comp.state.sequences.remove(&key);
                }
            }

            let current_step = comp
                .state
                .sequences
                .get(&key)
                .map(|(idx, _, _)| *idx)
                .unwrap_or(0);

            if matches_event(&comp.step_exprs[current_step], event, event.event_ts) {
                let entry = comp
                    .state
                    .sequences
                    .entry(key.clone())
                    .or_insert_with(|| (0, ev_epoch, Vec::new()));
                entry.0 += 1;
                entry.2.push(event.id);

                if entry.0 >= comp.step_exprs.len() {
                    let (_, started, matched_ids) = comp.state.sequences.remove(&key)?;
                    if ev_epoch - started <= win {
                        return Some(FiredDetection {
                            rule_id: comp.rule.id,
                            rule_name: comp.rule.name.clone(),
                            group_key: key.clone(),
                            severity: comp.rule.severity,
                            suppression_seconds: comp.rule.suppression_seconds,
                            event_ids: matched_ids,
                            fired_at: event.event_ts,
                            reason: format!(
                                "ordered {}-step sequence completed for '{}' in {}s",
                                comp.step_exprs.len(),
                                key,
                                ev_epoch - started
                            ),
                        });
                    }
                }
            } else if current_step > 0 && matches_event(&comp.step_exprs[0], event, event.event_ts)
            {
                // Restart sequence window from fresh step 0 match
                comp.state
                    .sequences
                    .insert(key, (1, ev_epoch, vec![event.id]));
            }
            None
        }

        RuleKind::RateChange {
            group_key,
            factor,
            short_window_seconds,
            baseline_window_seconds,
            min_events,
            ..
        } => {
            let expr = comp.primary_expr.as_ref()?;
            if !matches_event(expr, event, event.event_ts) {
                return None;
            }
            let key = resolve_key(event, group_key.as_deref());
            let short_w = (*short_window_seconds).max(1);
            let base_w = (*baseline_window_seconds).max(short_w * 2);
            let entries = comp.state.buckets.entry(key.clone()).or_default();
            entries.retain(|(ts, _)| *ts > ev_epoch - base_w);
            entries.push((ev_epoch, event.id));

            let short_hits: Vec<i64> = entries
                .iter()
                .filter(|(ts, _)| *ts > ev_epoch - short_w)
                .map(|(_, id)| *id)
                .collect();
            if (short_hits.len() as u32) < *min_events {
                return None;
            }
            let prior_count = entries.len().saturating_sub(short_hits.len());
            let prior_span = (base_w - short_w).max(1) as f64;
            let baseline_rate = (prior_count as f64 / prior_span).max(0.01);
            let short_rate = short_hits.len() as f64 / short_w as f64;

            let cooled_down = comp
                .state
                .last_fired_epoch
                .get(&key)
                .is_none_or(|&lf| ev_epoch - lf >= short_w);

            if short_rate >= baseline_rate * (*factor) && cooled_down {
                comp.state.last_fired_epoch.insert(key.clone(), ev_epoch);
                return Some(FiredDetection {
                    rule_id: comp.rule.id,
                    rule_name: comp.rule.name.clone(),
                    group_key: key.clone(),
                    severity: comp.rule.severity,
                    suppression_seconds: comp.rule.suppression_seconds,
                    event_ids: short_hits,
                    fired_at: event.event_ts,
                    reason: format!(
                        "rate {:.2}/s exceeded {:.1}x baseline ({:.2}/s) for '{}'",
                        short_rate, factor, baseline_rate, key
                    ),
                });
            }
            None
        }

        RuleKind::FirstSeen {
            value_field,
            scope_field,
            ..
        } => {
            let expr = comp.primary_expr.as_ref()?;
            if !matches_event(expr, event, event.event_ts) {
                return None;
            }
            let val = event_field_str(event, value_field)?;
            let scope = resolve_key(event, scope_field.as_deref());
            let seen = comp.state.seen_values.entry(scope.clone()).or_default();
            let had_prior = !seen.is_empty();
            if seen.insert(val.clone()) && had_prior {
                return Some(FiredDetection {
                    rule_id: comp.rule.id,
                    rule_name: comp.rule.name.clone(),
                    group_key: format!("{scope}:{val}"),
                    severity: comp.rule.severity,
                    suppression_seconds: comp.rule.suppression_seconds,
                    event_ids: vec![event.id],
                    fired_at: event.event_ts,
                    reason: format!("first-seen {value_field}='{val}' on scope '{scope}'"),
                });
            }
            None
        }

        RuleKind::Absence { group_key, .. } => {
            let expr = comp.primary_expr.as_ref()?;
            if matches_event(expr, event, event.event_ts) {
                if let Some(key) = event_field_str(event, group_key) {
                    comp.state.last_seen_by_key.insert(key, ev_epoch);
                }
            }
            None
        }

        RuleKind::DistinctCount {
            group_key,
            distinct_field,
            threshold,
            window_seconds,
            ..
        } => {
            let expr = comp.primary_expr.as_ref()?;
            if !matches_event(expr, event, event.event_ts) {
                return None;
            }
            let key = event_field_str(event, group_key)?;
            let dval = event_field_str(event, distinct_field)?;
            let win = (*window_seconds).max(1);
            let cutoff = ev_epoch - win;

            let entries = comp.state.distinct_windows.entry(key.clone()).or_default();
            entries.retain(|(ts, _, _)| *ts > cutoff);
            entries.push((ev_epoch, event.id, dval));

            let distinct: BTreeSet<&str> = entries.iter().map(|(_, _, v)| v.as_str()).collect();
            let cooled_down = comp
                .state
                .last_fired_epoch
                .get(&key)
                .is_none_or(|&lf| ev_epoch - lf >= win);

            if distinct.len() >= *threshold as usize && cooled_down {
                comp.state.last_fired_epoch.insert(key.clone(), ev_epoch);
                let ids: Vec<i64> = entries.iter().map(|(_, id, _)| *id).collect();
                return Some(FiredDetection {
                    rule_id: comp.rule.id,
                    rule_name: comp.rule.name.clone(),
                    group_key: key.clone(),
                    severity: comp.rule.severity,
                    suppression_seconds: comp.rule.suppression_seconds,
                    event_ids: ids,
                    fired_at: event.event_ts,
                    reason: format!(
                        "'{}' observed across {} distinct {} values within {}s",
                        key,
                        distinct.len(),
                        distinct_field,
                        win
                    ),
                });
            }
            None
        }
    }
}

/// Runs a side-effect-free dry run of `rule` over an ordered slice of events and returns all hypothetical firings.
pub fn dry_run_rule(
    rule: &DetectionRule,
    events: &[NormalizedEvent],
) -> Result<Vec<FiredDetection>> {
    let mut probe = rule.clone();
    probe.enabled = true;
    let mut engine = CorrelationEngine::new();
    engine.load_rules(&[probe], &BTreeMap::new())?;

    let mut ordered = events.to_vec();
    ordered.sort_by_key(|e| (e.event_ts, e.id));

    let mut out = Vec::new();
    for ev in &ordered {
        out.extend(engine.evaluate_event(ev));
    }
    Ok(out)
}

/// Portable rule pack file format with validation and pre-import diff calculation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulePack {
    pub pack_name: String,
    pub version: String,
    pub rules: Vec<DetectionRule>,
}

/// Diff summary computed before importing a [`RulePack`].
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

/// Bundled starter detection pack covering SSH brute force, SSH compromise sequence, Windows JSON logon failures,
/// web path traversal / scanning, firewall deny bursts, privilege escalation, and lateral movement across hosts.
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

/// Computes MITRE ATT&CK technique coverage across enabled detection rules.
pub fn compute_attack_coverage(rules: &[DetectionRule]) -> Vec<(String, Vec<String>)> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rule in rules.iter().filter(|r| r.enabled) {
        for tech in &rule.attack_techniques {
            map.entry(tech.clone()).or_default().push(rule.name.clone());
        }
    }
    map.into_iter().collect()
}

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

        // Advance past the 120s window and send 5 fresh events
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

        // Out-of-order success first must not fire
        assert!(engine1
            .evaluate_event(&sample_event(1, t0, "203.0.113.7", "ssh_login", "success"))
            .is_empty());

        // Step 1 (failure) arrives prior to restart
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

        // Simulated restart restores state snapshot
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
