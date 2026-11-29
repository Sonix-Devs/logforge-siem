use super::*;

impl SqliteStore {
    pub fn upsert_rule(&self, rule: &DetectionRule, now: DateTime<Utc>) -> Result<DetectionRule> {
        let logic_json =
            serde_json::to_string(&rule.logic).map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
        let tags_json = serde_json::to_string(&rule.tags).unwrap_or_else(|_| "[]".to_string());
        let attack_json =
            serde_json::to_string(&rule.attack_techniques).unwrap_or_else(|_| "[]".to_string());

        let existing: Option<(i64, u32)> = self
            .conn
            .query_row(
                "SELECT id, version FROM rules WHERE name = ?1",
                params![rule.name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?;

        let (rule_id, version) = if let Some((id, prev_ver)) = existing {
            let next_ver = prev_ver + 1;
            self.conn
                .execute(
                    "UPDATE rules SET
                        description = ?1, severity = ?2, logic_json = ?3,
                        suppression_seconds = ?4, enabled = ?5, tags_json = ?6,
                        attack_json = ?7, author = ?8, version = ?9, is_demo = ?10, updated_at = ?11
                     WHERE id = ?12",
                    params![
                        rule.description,
                        rule.severity.as_str(),
                        logic_json,
                        rule.suppression_seconds,
                        i64::from(rule.enabled),
                        tags_json,
                        attack_json,
                        rule.author,
                        next_ver,
                        i64::from(rule.is_demo),
                        now.to_rfc3339(),
                        id,
                    ],
                )
                .map_err(map_sql_err)?;
            (id, next_ver)
        } else {
            self.conn
                .execute(
                    "INSERT INTO rules (
                        name, description, severity, logic_json, suppression_seconds,
                        enabled, tags_json, attack_json, author, version, is_demo, updated_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, ?11)",
                    params![
                        rule.name,
                        rule.description,
                        rule.severity.as_str(),
                        logic_json,
                        rule.suppression_seconds,
                        i64::from(rule.enabled),
                        tags_json,
                        attack_json,
                        rule.author,
                        i64::from(rule.is_demo),
                        now.to_rfc3339(),
                    ],
                )
                .map_err(map_sql_err)?;
            (self.conn.last_insert_rowid(), 1)
        };

        let saved = self.get_rule(rule_id)?;
        let snapshot = serde_json::to_string(&saved).unwrap_or_else(|_| "{}".to_string());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO rule_versions (rule_id, version, snapshot_json, changed_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![rule_id, version, snapshot, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        let _ = self.ensure_category_color("rule", &saved.name, now);
        Ok(saved)
    }

    pub fn get_rule(&self, id: i64) -> Result<DetectionRule> {
        self.conn
            .query_row(
                "SELECT id, name, description, severity, logic_json, suppression_seconds,
                        enabled, tags_json, attack_json, author, version, is_demo, updated_at
                 FROM rules WHERE id = ?1",
                params![id],
                map_rule_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "rule",
                id: id.to_string(),
            })
    }

    pub fn list_rules(&self) -> Result<Vec<DetectionRule>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, severity, logic_json, suppression_seconds,
                        enabled, tags_json, attack_json, author, version, is_demo, updated_at
                 FROM rules ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt.query_map([], map_rule_row).map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn set_rule_enabled(&self, id: i64, enabled: bool, now: DateTime<Utc>) -> Result<()> {
        let n = self
            .conn
            .execute(
                "UPDATE rules SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
                params![i64::from(enabled), now.to_rfc3339(), id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "rule",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn list_rule_history(&self, rule_id: i64) -> Result<Vec<(u32, DateTime<Utc>, String)>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT version, changed_at, snapshot_json
                 FROM rule_versions WHERE rule_id = ?1 ORDER BY version DESC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![rule_id], |r| {
                let ts: String = r.get(1)?;
                Ok((
                    r.get::<_, u32>(0)?,
                    parse_ts_utc(&ts),
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn save_rule_state(
        &self,
        rule_id: i64,
        state_json: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO rule_state (rule_id, state_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(rule_id) DO UPDATE SET
                    state_json = excluded.state_json,
                    updated_at = excluded.updated_at",
                params![rule_id, state_json, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn load_all_rule_states(&self) -> Result<BTreeMap<i64, String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT rule_id, state_json FROM rule_state")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(map_sql_err)?;
        let mut out = BTreeMap::new();
        for r in rows {
            let (id, json) = r.map_err(map_sql_err)?;
            out.insert(id, json);
        }
        Ok(out)
    }

    pub fn add_suppression(
        &self,
        rule_id: Option<i64>,
        match_key: &str,
        reason: &str,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Suppression> {
        self.conn
            .execute(
                "INSERT INTO suppressions (rule_id, match_key, reason, expires_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    rule_id,
                    match_key,
                    reason,
                    expires_at.to_rfc3339(),
                    now.to_rfc3339()
                ],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        Ok(Suppression {
            id,
            rule_id,
            match_key: match_key.to_string(),
            reason: reason.to_string(),
            expires_at,
            created_at: now,
        })
    }

    pub fn is_suppressed(&self, rule_id: i64, key: &str, now: DateTime<Utc>) -> Result<bool> {
        let now_str = now.to_rfc3339();
        let found: i64 = self
            .conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM suppressions
                    WHERE (rule_id IS NULL OR rule_id = ?1)
                      AND match_key = ?2
                      AND expires_at > ?3
                )",
                params![rule_id, key, now_str],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        Ok(found != 0)
    }
}
