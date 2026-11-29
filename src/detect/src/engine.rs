use super::*;

pub(crate) struct CompiledDetection {
    rule: DetectionRule,
    primary_expr: Option<Expr>,
    step_exprs: Vec<Expr>,
    state: PersistedRuleState,
}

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

    pub fn export_states(&self) -> BTreeMap<i64, String> {
        let mut out = BTreeMap::new();
        for (id, comp) in &self.rules {
            if let Ok(json) = serde_json::to_string(&comp.state) {
                out.insert(*id, json);
            }
        }
        out
    }

    pub fn evaluate_event(&mut self, event: &NormalizedEvent) -> Vec<FiredDetection> {
        let mut fired = Vec::new();
        for comp in self.rules.values_mut() {
            if let Some(hit) = evaluate_single(comp, event) {
                fired.push(hit);
            }
        }
        fired
    }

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

pub(crate) fn compile_rule(
    rule: DetectionRule,
    state: PersistedRuleState,
) -> Result<CompiledDetection> {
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
            let key = event_field_str(event, group_key)?;
            let win = (*window_seconds).max(1);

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
