use super::*;

impl LogforgeService {
    pub fn upsert_rule(&self, actor: &str, rule: &DetectionRule) -> Result<DetectionRule> {
        let now = self.now();
        let mut guard = self.lock()?;
        let saved = guard.store.upsert_rule(rule, now)?;
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            "rule.upsert",
            &format!("saved rule '{}' v{}", saved.name, saved.version),
        )?;
        Ok(saved)
    }

    pub fn list_rules(&self) -> Result<Vec<DetectionRule>> {
        self.lock()?.store.list_rules()
    }

    pub fn get_rule(&self, id: i64) -> Result<DetectionRule> {
        self.lock()?.store.get_rule(id)
    }

    pub fn set_rule_enabled(&self, actor: &str, id: i64, enabled: bool) -> Result<()> {
        let now = self.now();
        let mut guard = self.lock()?;
        guard.store.set_rule_enabled(id, enabled, now)?;
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            if enabled {
                "rule.enable"
            } else {
                "rule.disable"
            },
            &format!("rule #{id} enabled={enabled}"),
        )?;
        Ok(())
    }

    pub fn list_rule_history(&self, id: i64) -> Result<Vec<(u32, DateTime<Utc>, String)>> {
        self.lock()?.store.list_rule_history(id)
    }

    pub fn test_rule_dry_run(&self, rule_id: i64, limit: usize) -> Result<Vec<FiredDetection>> {
        let now = self.now();
        let guard = self.lock()?;
        let rule = guard.store.get_rule(rule_id)?;
        let resp = guard.store.search_events(&SearchRequest {
            query: "*".to_string(),
            from: None,
            to: None,
            timezone: chrono_tz::UTC,
            limit: limit.clamp(1, 50_000),
            offset: 0,
            now,
            summary: false,
        })?;
        dry_run_rule(&rule, &resp.events)
    }

    pub fn export_rule_pack(&self) -> Result<RulePack> {
        let rules = self.list_rules()?;
        Ok(RulePack {
            pack_name: "logforge-exported-rules".to_string(),
            version: "1.0.0".to_string(),
            rules,
        })
    }

    pub fn preview_rule_pack_import(&self, pack: &RulePack) -> Result<RulePackDiff> {
        pack.validate()?;
        let existing = self.list_rules()?;
        Ok(pack.diff_against(&existing))
    }

    pub fn import_rule_pack(&self, actor: &str, pack: &RulePack) -> Result<RulePackDiff> {
        pack.validate()?;
        let now = self.now();
        let mut guard = self.lock()?;
        let existing = guard.store.list_rules()?;
        let diff = pack.diff_against(&existing);
        for rule in &pack.rules {
            guard.store.upsert_rule(rule, now)?;
        }
        reload_engine(&mut guard)?;
        guard.store.append_audit(
            now,
            actor,
            "rule.import_pack",
            &format!(
                "imported pack '{}' (added={}, modified={})",
                pack.pack_name,
                diff.added.len(),
                diff.modified.len()
            ),
        )?;
        Ok(diff)
    }

    pub fn attack_coverage(&self) -> Result<Vec<(String, Vec<String>)>> {
        let rules = self.list_rules()?;
        Ok(compute_attack_coverage(&rules))
    }

    pub fn evaluate_absence_rules(&self) -> Result<u64> {
        let now = self.now();
        let mut guard = self.lock()?;
        let hits = guard.engine.check_absences(now);
        let mut count = 0;
        for hit in hits {
            if handle_fired_detection(&mut guard, &hit, false, now)? {
                count += 1;
            }
        }
        for (rule_id, state_json) in guard.engine.export_states() {
            guard.store.save_rule_state(rule_id, &state_json, now)?;
        }
        Ok(count)
    }

    pub fn add_suppression(
        &self,
        actor: &str,
        rule_id: Option<i64>,
        match_key: &str,
        reason: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<Suppression> {
        let now = self.now();
        let guard = self.lock()?;
        let sup = guard
            .store
            .add_suppression(rule_id, match_key, reason, expires_at, now)?;
        guard.store.append_audit(
            now,
            actor,
            "suppression.add",
            &format!(
                "suppressed key '{match_key}' until {}",
                expires_at.to_rfc3339()
            ),
        )?;
        Ok(sup)
    }

    pub fn list_alerts(&self, status: Option<AlertStatus>) -> Result<Vec<Alert>> {
        self.lock()?.store.list_alerts(status)
    }

    pub fn get_alert(&self, id: i64) -> Result<(Alert, Vec<NormalizedEvent>, Vec<Note>)> {
        let guard = self.lock()?;
        let alert = guard.store.get_alert(id)?;
        let events = guard.store.get_events_by_ids(&alert.event_ids)?;
        let notes = guard.store.list_alert_notes(id)?;
        Ok((alert, events, notes))
    }

    pub fn acknowledge_alerts(&self, actor: &str, ids: &[i64]) -> Result<usize> {
        let now = self.now();
        let guard = self.lock()?;
        let n = guard
            .store
            .update_alert_status(ids, AlertStatus::Acknowledged, None)?;
        guard.store.append_audit(
            now,
            actor,
            "alert.ack",
            &format!("acknowledged {n} alert(s)"),
        )?;
        Ok(n)
    }

    pub fn close_alerts(&self, actor: &str, ids: &[i64], reason: &str) -> Result<usize> {
        let now = self.now();
        let guard = self.lock()?;
        let n = guard
            .store
            .update_alert_status(ids, AlertStatus::Closed, Some(reason))?;
        guard.store.append_audit(
            now,
            actor,
            "alert.close",
            &format!("closed {n} alert(s): {reason}"),
        )?;
        Ok(n)
    }

    pub fn assign_alert(&self, actor: &str, id: i64, assignee: &str) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.assign_alert(id, assignee)?;
        guard.store.append_audit(
            now,
            actor,
            "alert.assign",
            &format!("assigned alert #{id} to {assignee}"),
        )?;
        Ok(())
    }

    pub fn add_alert_note(&self, actor: &str, alert_id: i64, body: &str) -> Result<Note> {
        let now = self.now();
        let guard = self.lock()?;
        let note = guard.store.add_alert_note(alert_id, actor, body, now)?;
        guard.store.append_audit(
            now,
            actor,
            "alert.note",
            &format!("added note to alert #{alert_id}"),
        )?;
        Ok(note)
    }

    pub fn create_case(
        &self,
        actor: &str,
        title: &str,
        severity: Severity,
        owner: Option<&str>,
        tags: &[String],
    ) -> Result<CaseRecord> {
        let now = self.now();
        let guard = self.lock()?;
        let case = guard
            .store
            .create_case(title, severity, owner, tags, false, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.create",
            &format!("created case #{} '{}'", case.id, case.title),
        )?;
        Ok(case)
    }

    pub fn link_alert_to_case(&self, actor: &str, case_id: i64, alert_id: i64) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.link_alert_to_case(case_id, alert_id, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.link_alert",
            &format!("linked alert #{alert_id} to case #{case_id}"),
        )?;
        Ok(())
    }

    pub fn add_case_note(&self, actor: &str, case_id: i64, body: &str) -> Result<Note> {
        let now = self.now();
        let guard = self.lock()?;
        let note = guard.store.add_case_note(case_id, actor, body, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.note",
            &format!("added note to case #{case_id}"),
        )?;
        Ok(note)
    }

    pub fn add_case_task(&self, actor: &str, case_id: i64, title: &str) -> Result<CaseTask> {
        let now = self.now();
        let guard = self.lock()?;
        let task = guard.store.add_case_task(case_id, title, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.task_add",
            &format!("added task '{}' to case #{case_id}", task.title),
        )?;
        Ok(task)
    }

    pub fn set_case_task_completed(
        &self,
        actor: &str,
        task_id: i64,
        completed: bool,
    ) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard
            .store
            .set_case_task_completed(task_id, completed, now)?;
        guard.store.append_audit(
            now,
            actor,
            "case.task_toggle",
            &format!("task #{task_id} completed={completed}"),
        )?;
        Ok(())
    }

    pub fn list_cases(&self) -> Result<Vec<CaseRecord>> {
        self.lock()?.store.list_cases()
    }

    pub fn get_case(&self, id: i64) -> Result<CaseRecord> {
        self.lock()?.store.get_case(id)
    }

    pub fn export_case(&self, id: i64, format: ExportFormat) -> Result<String> {
        let case = self.get_case(id)?;
        render_case_report(&case, format)
    }
}
