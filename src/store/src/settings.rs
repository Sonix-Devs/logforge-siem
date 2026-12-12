use super::*;

impl SqliteStore {
    pub fn save_dashboard(
        &self,
        name: &str,
        description: &str,
        panels: &[DashboardPanel],
        now: DateTime<Utc>,
    ) -> Result<Dashboard> {
        self.conn
            .execute(
                "INSERT INTO dashboards (name, description, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET
                    description = excluded.description,
                    updated_at = excluded.updated_at",
                params![name, description, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        let dash_id: i64 = self
            .conn
            .query_row(
                "SELECT id FROM dashboards WHERE name = ?1",
                params![name],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "DELETE FROM dashboard_panels WHERE dashboard_id = ?1",
                params![dash_id],
            )
            .map_err(map_sql_err)?;
        for (idx, p) in panels.iter().enumerate() {
            self.conn
                .execute(
                    "INSERT INTO dashboard_panels
                        (dashboard_id, title, panel_kind, saved_query_id, query_override, position, width_cols)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        dash_id,
                        p.title,
                        p.panel_kind,
                        p.saved_query_id,
                        p.query_override,
                        idx as i64,
                        i64::from(p.width_cols),
                    ],
                )
                .map_err(map_sql_err)?;
        }
        self.get_dashboard_by_name(name)
    }

    pub fn get_dashboard_by_name(&self, name: &str) -> Result<Dashboard> {
        let (id, dash_name, desc, updated): (i64, String, String, String) = self
            .conn
            .query_row(
                "SELECT id, name, description, updated_at FROM dashboards WHERE name = ?1",
                params![name],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "dashboard",
                id: name.to_string(),
            })?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, dashboard_id, title, panel_kind, saved_query_id, query_override, position, width_cols
                 FROM dashboard_panels WHERE dashboard_id = ?1 ORDER BY position ASC",
            )
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map(params![id], |r| {
                Ok(DashboardPanel {
                    id: r.get(0)?,
                    dashboard_id: r.get(1)?,
                    title: r.get(2)?,
                    panel_kind: r.get(3)?,
                    saved_query_id: r.get(4)?,
                    query_override: r.get(5)?,
                    position: r.get::<_, i64>(6)? as u32,
                    width_cols: r.get::<_, i64>(7)? as u8,
                })
            })
            .map_err(map_sql_err)?;
        let panels = collect_rows(mapped)?;
        Ok(Dashboard {
            id,
            name: dash_name,
            description: desc,
            panels,
            updated_at: parse_ts_utc(&updated),
        })
    }

    pub fn list_dashboards(&self) -> Result<Vec<Dashboard>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM dashboards ORDER BY name ASC")
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(map_sql_err)?;
        let names: Vec<String> = collect_rows(mapped)?;
        let mut out = Vec::with_capacity(names.len());
        for n in names {
            out.push(self.get_dashboard_by_name(&n)?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_notification(
        &self,
        event_kind: &str,
        severity: Severity,
        title: &str,
        summary: &str,
        target_kind: Option<&str>,
        target_id: Option<i64>,
        dedup_key: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<NotificationItem>> {
        let rule: Option<(String, i64, i64)> = self
            .conn
            .query_row(
                "SELECT min_severity, enabled, dedup_seconds
                 FROM notification_rules WHERE event_kind = ?1",
                params![event_kind],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(map_sql_err)?;

        if let Some((min_sev_str, enabled, dedup_secs)) = rule {
            if enabled == 0 {
                return Ok(None);
            }
            let min_sev = Severity::parse(&min_sev_str).unwrap_or(Severity::Low);
            if severity < min_sev {
                return Ok(None);
            }
            let cutoff = now.timestamp() - dedup_secs;
            let recent_dup: i64 = self
                .conn
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM notifications
                        WHERE dedup_key = ?1 AND created_epoch >= ?2
                    )",
                    params![dedup_key, cutoff],
                    |r| r.get(0),
                )
                .map_err(map_sql_err)?;
            if recent_dup != 0 {
                return Ok(None);
            }
        }

        self.conn
            .execute(
                "INSERT INTO notifications
                    (event_kind, severity, title, summary, target_kind, target_id, dedup_key, is_read, created_at, created_epoch)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)",
                params![
                    event_kind,
                    severity.as_str(),
                    title,
                    summary,
                    target_kind,
                    target_id,
                    dedup_key,
                    now.to_rfc3339(),
                    now.timestamp(),
                ],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        Ok(Some(NotificationItem {
            id,
            event_kind: event_kind.to_string(),
            severity,
            title: title.to_string(),
            summary: summary.to_string(),
            target_kind: target_kind.map(ToString::to_string),
            target_id,
            read: false,
            created_at: now,
        }))
    }

    pub fn list_notifications(&self, unread_only: bool) -> Result<Vec<NotificationItem>> {
        let sql = if unread_only {
            "SELECT id, event_kind, severity, title, summary, target_kind, target_id, is_read, created_at
             FROM notifications WHERE is_read = 0 ORDER BY created_epoch DESC, id DESC LIMIT 200"
        } else {
            "SELECT id, event_kind, severity, title, summary, target_kind, target_id, is_read, created_at
             FROM notifications ORDER BY created_epoch DESC, id DESC LIMIT 200"
        };
        let mut stmt = self.conn.prepare(sql).map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let sev: String = r.get(2)?;
                let ts: String = r.get(8)?;
                Ok(NotificationItem {
                    id: r.get(0)?,
                    event_kind: r.get(1)?,
                    severity: Severity::parse(&sev).unwrap_or(Severity::Informational),
                    title: r.get(3)?,
                    summary: r.get(4)?,
                    target_kind: r.get(5)?,
                    target_id: r.get(6)?,
                    read: r.get::<_, i64>(7)? != 0,
                    created_at: parse_ts_utc(&ts),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn mark_notification_read(&self, id: i64) -> Result<()> {
        self.conn
            .execute(
                "UPDATE notifications SET is_read = 1 WHERE id = ?1",
                params![id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn ensure_category_color(
        &self,
        namespace: &str,
        entity_key: &str,
        now: DateTime<Utc>,
    ) -> Result<(String, String)> {
        if let Some(pair) = self
            .conn
            .query_row(
                "SELECT light_hex, dark_hex FROM category_colors
                 WHERE namespace = ?1 AND entity_key = ?2",
                params![namespace, entity_key],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?
        {
            return Ok(pair);
        }

        const LIGHT_8: [&str; 8] = [
            "#2B6CD4", "#D9730D", "#1B9A66", "#C42E67", "#7449D1", "#0E94A3", "#A88400", "#66727F",
        ];
        const DARK_8: [&str; 8] = [
            "#6EA2F2", "#F2A04D", "#4CC796", "#F07AA3", "#A58AF0", "#4CC4D1", "#E0BC3A", "#A1ABB6",
        ];

        let slot: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM category_colors WHERE namespace = ?1",
                params![namespace],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        let (light_hex, dark_hex) = if (slot as usize) < LIGHT_8.len() {
            (
                LIGHT_8[slot as usize].to_string(),
                DARK_8[slot as usize].to_string(),
            )
        } else {
            golden_angle_oklch_pair(slot as usize)
        };

        self.conn
            .execute(
                "INSERT OR IGNORE INTO category_colors
                    (namespace, entity_key, slot_index, light_hex, dark_hex, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    namespace,
                    entity_key,
                    slot,
                    light_hex,
                    dark_hex,
                    now.to_rfc3339()
                ],
            )
            .map_err(map_sql_err)?;
        Ok((light_hex, dark_hex))
    }

    pub fn set_category_color(
        &self,
        namespace: &str,
        entity_key: &str,
        light_hex: &str,
        dark_hex: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let _ = self.ensure_category_color(namespace, entity_key, now)?;
        self.conn
            .execute(
                "UPDATE category_colors SET light_hex = ?1, dark_hex = ?2
                 WHERE namespace = ?3 AND entity_key = ?4",
                params![light_hex, dark_hex, namespace, entity_key],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_category_colors(&self) -> Result<Vec<(String, String, String, String)>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT namespace, entity_key, light_hex, dark_hex
                 FROM category_colors ORDER BY namespace ASC, slot_index ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn save_config(&self, cfg: &AppConfig, now: DateTime<Utc>) -> Result<()> {
        cfg.validate()?;
        let json = serde_json::to_string(cfg).map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
        self.conn
            .execute(
                "INSERT INTO settings (key, value_json, updated_at)
                 VALUES ('app_config', ?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![json, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn load_config(&self) -> Result<AppConfig> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_config'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;
        if let Some(json) = raw {
            let mut cfg: AppConfig =
                serde_json::from_str(&json).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            cfg.database_path = self.path.clone();
            Ok(cfg)
        } else {
            Ok(AppConfig {
                database_path: self.path.clone(),
                ..AppConfig::default()
            })
        }
    }

    pub fn clear_demo_data(&mut self) -> Result<u64> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        let mut removed: usize = 0;
        removed += tx
            .execute("DELETE FROM cases WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM alerts WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM events WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM rules WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        removed += tx
            .execute("DELETE FROM sources WHERE is_demo = 1", [])
            .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;
        Ok(removed as u64)
    }

    pub fn overview_snapshot(&self, now: DateTime<Utc>) -> Result<OverviewSnapshot> {
        let total_events = self.table_count("events")?;
        let cutoff_24h = (now - Duration::hours(24)).timestamp();
        let events_last_24h: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE event_ts_epoch >= ?1",
                params![cutoff_24h],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let open_alerts: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM alerts WHERE status != 'closed'",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let open_cases: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM cases WHERE status IN ('open', 'in_progress')",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let malformed_total = self.table_count("malformed_events")?;
        let dropped_total: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(dropped_count), 0) FROM sources",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;
        let unread_notifications: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM notifications WHERE is_read = 0",
                [],
                |r| r.get(0),
            )
            .map_err(map_sql_err)?;

        let bucket_seconds = 3_600_i64;
        let first_bucket = (cutoff_24h / bucket_seconds) * bucket_seconds;
        let events_over_time: Vec<HistogramBucket> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT (event_ts_epoch / ?1) * ?1 AS bucket, COUNT(*)
                     FROM events WHERE event_ts_epoch >= ?2
                     GROUP BY bucket ORDER BY bucket",
                )
                .map_err(map_sql_err)?;
            let mapped = stmt
                .query_map(params![bucket_seconds, first_bucket], |r| {
                    Ok(HistogramBucket {
                        bucket_epoch: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(mapped)?
        };
        let top_facet = |column: &str| -> Result<Vec<FacetCount>> {
            let sql = format!(
                "SELECT {column}, COUNT(*) AS n FROM events
                 WHERE event_ts_epoch >= ?1 AND {column} IS NOT NULL AND {column} != ''
                 GROUP BY {column} ORDER BY n DESC LIMIT 6"
            );
            let mut stmt = self.conn.prepare(&sql).map_err(map_sql_err)?;
            let mapped = stmt
                .query_map(params![cutoff_24h], |r| {
                    Ok(FacetCount {
                        value: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(mapped)
        };
        let top_hosts = top_facet("host")?;
        let top_sources: Vec<FacetCount> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT s.name, COUNT(*) AS n FROM events e
                     JOIN sources s ON s.id = e.source_id
                     WHERE e.event_ts_epoch >= ?1
                     GROUP BY s.name ORDER BY n DESC LIMIT 6",
                )
                .map_err(map_sql_err)?;
            let mapped = stmt
                .query_map(params![cutoff_24h], |r| {
                    Ok(FacetCount {
                        value: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(mapped)?
        };

        let alerts_by_severity = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT severity, COUNT(*) FROM alerts
                     WHERE status != 'closed' GROUP BY severity ORDER BY COUNT(*) DESC",
                )
                .map_err(map_sql_err)?;
            let mapped = stmt
                .query_map([], |r| {
                    Ok(FacetCount {
                        value: r.get(0)?,
                        count: r.get::<_, i64>(1)? as u64,
                    })
                })
                .map_err(map_sql_err)?;
            collect_rows(mapped)?
        };

        let quiet_sources: Vec<String> = self
            .list_sources()?
            .into_iter()
            .filter(|s| {
                s.enabled
                    && s.last_event_at
                        .is_some_and(|last| (now - last) > Duration::minutes(30))
            })
            .map(|s| s.name)
            .collect();

        let breakdown = self.storage_breakdown()?;

        Ok(OverviewSnapshot {
            total_events,
            events_last_24h: events_last_24h.max(0) as u64,
            open_alerts: open_alerts.max(0) as u64,
            open_cases: open_cases.max(0) as u64,
            malformed_total,
            dropped_total: dropped_total.max(0) as u64,
            unread_notifications: unread_notifications.max(0) as u64,
            events_over_time,
            top_hosts,
            top_sources,
            alerts_by_severity,
            quiet_sources,
            database_bytes: breakdown.database_bytes,
        })
    }
}
