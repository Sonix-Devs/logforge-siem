use super::*;

impl SqliteStore {
    #[allow(clippy::too_many_arguments)]
    pub fn raise_or_merge_alert(
        &self,
        rule_id: i64,
        rule_name: &str,
        group_key: &str,
        severity: Severity,
        suppression_seconds: i64,
        event_ids: &[i64],
        summary: &str,
        is_demo: bool,
        fired_at: DateTime<Utc>,
    ) -> Result<(Alert, bool)> {
        let cutoff = fired_at.timestamp() - suppression_seconds.max(0);
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM alerts
                 WHERE rule_id = ?1 AND group_key = ?2 AND status != 'closed' AND last_seen_epoch >= ?3
                 ORDER BY last_seen_epoch DESC LIMIT 1",
                params![rule_id, group_key, cutoff],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        let (alert_id, is_new) = if let Some(id) = existing {
            self.conn
                .execute(
                    "UPDATE alerts
                     SET last_seen_at = ?1, last_seen_epoch = ?2, hit_count = hit_count + 1
                     WHERE id = ?3",
                    params![fired_at.to_rfc3339(), fired_at.timestamp(), id],
                )
                .map_err(map_sql_err)?;
            (id, false)
        } else {
            self.conn
                .execute(
                    "INSERT INTO alerts (
                        rule_id, rule_name, group_key, severity, status,
                        first_seen_at, last_seen_at, last_seen_epoch, hit_count, summary, is_demo
                    ) VALUES (?1, ?2, ?3, ?4, 'new', ?5, ?5, ?6, 1, ?7, ?8)",
                    params![
                        rule_id,
                        rule_name,
                        group_key,
                        severity.as_str(),
                        fired_at.to_rfc3339(),
                        fired_at.timestamp(),
                        summary,
                        i64::from(is_demo),
                    ],
                )
                .map_err(map_sql_err)?;
            (self.conn.last_insert_rowid(), true)
        };

        for ev_id in event_ids {
            let _ = self.conn.execute(
                "INSERT OR IGNORE INTO alert_events (alert_id, event_id) VALUES (?1, ?2)",
                params![alert_id, ev_id],
            );
        }

        Ok((self.get_alert(alert_id)?, is_new))
    }

    pub fn get_alert(&self, id: i64) -> Result<Alert> {
        let mut alert = self
            .conn
            .query_row(
                "SELECT id, rule_id, rule_name, group_key, severity, status, close_reason,
                        assignee, first_seen_at, last_seen_at, hit_count, summary, is_demo
                 FROM alerts WHERE id = ?1",
                params![id],
                map_alert_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "alert",
                id: id.to_string(),
            })?;
        alert.event_ids = self.list_alert_event_ids(id)?;
        Ok(alert)
    }

    pub(crate) fn list_alert_event_ids(&self, alert_id: i64) -> Result<Vec<i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT event_id FROM alert_events WHERE alert_id = ?1 ORDER BY event_id ASC")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![alert_id], |r| r.get::<_, i64>(0))
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn list_alerts(&self, status_filter: Option<AlertStatus>) -> Result<Vec<Alert>> {
        let mut alerts = if let Some(st) = status_filter {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, rule_id, rule_name, group_key, severity, status, close_reason,
                            assignee, first_seen_at, last_seen_at, hit_count, summary, is_demo
                     FROM alerts WHERE status = ?1 ORDER BY last_seen_epoch DESC, id DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![st.as_str()], map_alert_row)
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, rule_id, rule_name, group_key, severity, status, close_reason,
                            assignee, first_seen_at, last_seen_at, hit_count, summary, is_demo
                     FROM alerts ORDER BY last_seen_epoch DESC, id DESC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt.query_map([], map_alert_row).map_err(map_sql_err)?;
            collect_rows(rows)?
        };
        for a in &mut alerts {
            a.event_ids = self.list_alert_event_ids(a.id)?;
        }
        Ok(alerts)
    }

    pub fn update_alert_status(
        &self,
        ids: &[i64],
        status: AlertStatus,
        close_reason: Option<&str>,
    ) -> Result<usize> {
        let mut updated = 0;
        for id in ids {
            updated += self
                .conn
                .execute(
                    "UPDATE alerts SET status = ?1, close_reason = COALESCE(?2, close_reason) WHERE id = ?3",
                    params![status.as_str(), close_reason, id],
                )
                .map_err(map_sql_err)?;
        }
        Ok(updated)
    }

    pub fn assign_alert(&self, id: i64, assignee: &str) -> Result<()> {
        let n = self
            .conn
            .execute(
                "UPDATE alerts SET assignee = ?1 WHERE id = ?2",
                params![assignee, id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "alert",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn add_alert_note(
        &self,
        alert_id: i64,
        author: &str,
        body: &str,
        now: DateTime<Utc>,
    ) -> Result<Note> {
        let _ = self.get_alert(alert_id)?;
        self.conn
            .execute(
                "INSERT INTO alert_notes (alert_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![alert_id, author, body, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(Note {
            id: self.conn.last_insert_rowid(),
            author: author.to_string(),
            body: body.to_string(),
            created_at: now,
        })
    }

    pub fn list_alert_notes(&self, alert_id: i64) -> Result<Vec<Note>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, author, body, created_at FROM alert_notes WHERE alert_id = ?1 ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![alert_id], |r| {
                let ts: String = r.get(3)?;
                Ok(Note {
                    id: r.get(0)?,
                    author: r.get(1)?,
                    body: r.get(2)?,
                    created_at: parse_ts_utc(&ts),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }
}
