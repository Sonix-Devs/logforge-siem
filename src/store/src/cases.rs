use super::*;

impl SqliteStore {
    pub fn create_case(
        &self,
        title: &str,
        severity: Severity,
        owner: Option<&str>,
        tags: &[String],
        is_demo: bool,
        now: DateTime<Utc>,
    ) -> Result<CaseRecord> {
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        let initial_history = serde_json::json!([{
            "timestamp": now.to_rfc3339(),
            "summary": format!("Case created with status open and severity {}", severity.as_str())
        }]);
        self.conn
            .execute(
                "INSERT INTO cases (title, severity, status, owner, tags_json, state_history_json, is_demo, created_at, updated_at)
                 VALUES (?1, ?2, 'open', ?3, ?4, ?5, ?6, ?7, ?7)",
                params![
                    title,
                    severity.as_str(),
                    owner,
                    tags_json,
                    initial_history.to_string(),
                    i64::from(is_demo),
                    now.to_rfc3339(),
                ],
            )
            .map_err(map_sql_err)?;
        self.get_case(self.conn.last_insert_rowid())
    }

    pub fn link_alert_to_case(
        &self,
        case_id: i64,
        alert_id: i64,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let _ = self.get_case(case_id)?;
        let _ = self.get_alert(alert_id)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO case_alerts (case_id, alert_id, linked_at) VALUES (?1, ?2, ?3)",
                params![case_id, alert_id, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE alerts SET status = 'linked_to_case' WHERE id = ?1",
                params![alert_id],
            )
            .map_err(map_sql_err)?;
        self.append_case_state_change(case_id, &format!("Alert #{alert_id} linked to case"), now)
    }

    pub fn update_case_status(
        &self,
        case_id: i64,
        status: CaseStatus,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let n = self
            .conn
            .execute(
                "UPDATE cases SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![status.as_str(), now.to_rfc3339(), case_id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "case",
                id: case_id.to_string(),
            });
        }
        self.append_case_state_change(
            case_id,
            &format!("Case status changed to {}", status.as_str()),
            now,
        )
    }

    fn append_case_state_change(
        &self,
        case_id: i64,
        summary: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let raw: String = self
            .conn
            .query_row(
                "SELECT state_history_json FROM cases WHERE id = ?1",
                params![case_id],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let mut arr: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap_or_default();
        arr.push(serde_json::json!({
            "timestamp": now.to_rfc3339(),
            "summary": summary,
        }));
        self.conn
            .execute(
                "UPDATE cases SET state_history_json = ?1, updated_at = ?2 WHERE id = ?3",
                params![
                    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string()),
                    now.to_rfc3339(),
                    case_id
                ],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn add_case_note(
        &self,
        case_id: i64,
        author: &str,
        body: &str,
        now: DateTime<Utc>,
    ) -> Result<Note> {
        let _ = self.get_case(case_id)?;
        self.conn
            .execute(
                "INSERT INTO case_notes (case_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![case_id, author, body, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "UPDATE cases SET updated_at = ?1 WHERE id = ?2",
                params![now.to_rfc3339(), case_id],
            )
            .map_err(map_sql_err)?;
        Ok(Note {
            id,
            author: author.to_string(),
            body: body.to_string(),
            created_at: now,
        })
    }

    pub fn add_case_task(&self, case_id: i64, title: &str, now: DateTime<Utc>) -> Result<CaseTask> {
        let _ = self.get_case(case_id)?;
        self.conn
            .execute(
                "INSERT INTO case_tasks (case_id, title, completed, created_at) VALUES (?1, ?2, 0, ?3)",
                params![case_id, title, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(CaseTask {
            id: self.conn.last_insert_rowid(),
            case_id,
            title: title.to_string(),
            completed: false,
            created_at: now,
            completed_at: None,
        })
    }

    pub fn set_case_task_completed(
        &self,
        task_id: i64,
        completed: bool,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let completed_at = completed.then(|| now.to_rfc3339());
        let n = self
            .conn
            .execute(
                "UPDATE case_tasks SET completed = ?1, completed_at = ?2 WHERE id = ?3",
                params![i64::from(completed), completed_at, task_id],
            )
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "case_task",
                id: task_id.to_string(),
            });
        }
        Ok(())
    }

    pub fn get_case(&self, id: i64) -> Result<CaseRecord> {
        let (
            title,
            sev_str,
            st_str,
            owner,
            tags_json,
            ev_json,
            hist_json,
            is_demo,
            created_str,
            updated_str,
        ): (
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            String,
            i64,
            String,
            String,
        ) = self
            .conn
            .query_row(
                "SELECT title, severity, status, owner, tags_json, event_ids_json,
                        state_history_json, is_demo, created_at, updated_at
                 FROM cases WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                },
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "case",
                id: id.to_string(),
            })?;

        let alert_ids = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT alert_id FROM case_alerts WHERE case_id = ?1 ORDER BY alert_id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![id], |r| r.get::<_, i64>(0))
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let mut event_ids: Vec<i64> = serde_json::from_str(&ev_json).unwrap_or_default();
        for aid in &alert_ids {
            for eid in self.list_alert_event_ids(*aid)? {
                if !event_ids.contains(&eid) {
                    event_ids.push(eid);
                }
            }
        }
        event_ids.sort_unstable();

        let notes = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, author, body, created_at FROM case_notes WHERE case_id = ?1 ORDER BY id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![id], |r| {
                    let ts: String = r.get(3)?;
                    Ok(Note {
                        id: r.get(0)?,
                        author: r.get(1)?,
                        body: r.get(2)?,
                        created_at: parse_ts_utc(&ts),
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let tasks = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, case_id, title, completed, created_at, completed_at
                     FROM case_tasks WHERE case_id = ?1 ORDER BY id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![id], |r| {
                    let created: String = r.get(4)?;
                    let completed_at: Option<String> = r.get(5)?;
                    Ok(CaseTask {
                        id: r.get(0)?,
                        case_id: r.get(1)?,
                        title: r.get(2)?,
                        completed: r.get::<_, i64>(3)? != 0,
                        created_at: parse_ts_utc(&created),
                        completed_at: completed_at.as_deref().map(parse_ts_utc),
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(rows)?
        };

        let mut timeline = Vec::new();
        let hist_items: Vec<serde_json::Value> =
            serde_json::from_str(&hist_json).unwrap_or_default();
        for item in hist_items {
            if let (Some(ts), Some(sum)) = (
                item.get("timestamp").and_then(|v| v.as_str()),
                item.get("summary").and_then(|v| v.as_str()),
            ) {
                timeline.push(TimelineEntry {
                    timestamp: parse_ts_utc(ts),
                    kind: "state_change".to_string(),
                    reference_id: id,
                    summary: sum.to_string(),
                });
            }
        }
        for aid in &alert_ids {
            if let Ok(alert) = self.get_alert(*aid) {
                timeline.push(TimelineEntry {
                    timestamp: alert.first_seen_at,
                    kind: "alert".to_string(),
                    reference_id: alert.id,
                    summary: format!(
                        "[{}] {} (key={}, count={})",
                        alert.severity.as_str(),
                        alert.rule_name,
                        alert.group_key,
                        alert.hit_count
                    ),
                });
            }
        }
        for eid in &event_ids {
            if let Ok(ev) = self.get_event(*eid) {
                timeline.push(TimelineEntry {
                    timestamp: ev.event_ts,
                    kind: "event".to_string(),
                    reference_id: ev.id,
                    summary: format!(
                        "host={} user={} msg={}",
                        ev.host.as_deref().unwrap_or("-"),
                        ev.user.as_deref().unwrap_or("-"),
                        ev.message
                    ),
                });
            }
        }
        for note in &notes {
            timeline.push(TimelineEntry {
                timestamp: note.created_at,
                kind: "note".to_string(),
                reference_id: note.id,
                summary: format!("{}: {}", note.author, note.body),
            });
        }
        for task in &tasks {
            if let Some(done_at) = task.completed_at {
                timeline.push(TimelineEntry {
                    timestamp: done_at,
                    kind: "task_completed".to_string(),
                    reference_id: task.id,
                    summary: format!("Task completed: {}", task.title),
                });
            }
        }
        timeline.sort_by(|a, b| {
            a.timestamp
                .cmp(&b.timestamp)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.reference_id.cmp(&b.reference_id))
        });

        Ok(CaseRecord {
            id,
            title,
            severity: Severity::parse(&sev_str).unwrap_or(Severity::Medium),
            status: CaseStatus::parse(&st_str).unwrap_or(CaseStatus::Open),
            owner,
            tags: serde_json::from_str(&tags_json).unwrap_or_default(),
            alert_ids,
            event_ids,
            notes,
            tasks,
            timeline,
            is_demo: is_demo != 0,
            created_at: parse_ts_utc(&created_str),
            updated_at: parse_ts_utc(&updated_str),
        })
    }

    pub fn list_cases(&self) -> Result<Vec<CaseRecord>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM cases ORDER BY updated_at DESC, id DESC")
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map([], |r| r.get::<_, i64>(0))
            .map_err(map_sql_err)?;
        let ids: Vec<i64> = collect_rows(mapped)?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.push(self.get_case(id)?);
        }
        Ok(out)
    }
}
