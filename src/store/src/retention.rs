use super::*;

impl SqliteStore {
    pub fn upsert_asset(&self, asset: &Asset) -> Result<Asset> {
        let tags_json = serde_json::to_string(&asset.tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO assets (host, ip_or_cidr, owner, role, criticality, tags_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(host) DO UPDATE SET
                    ip_or_cidr = excluded.ip_or_cidr,
                    owner = excluded.owner,
                    role = excluded.role,
                    criticality = excluded.criticality,
                    tags_json = excluded.tags_json",
                params![
                    asset.host,
                    asset.ip_or_cidr,
                    asset.owner,
                    asset.role,
                    asset.criticality.as_str(),
                    tags_json
                ],
            )
            .map_err(map_sql_err)?;
        self.conn
            .query_row(
                "SELECT id, host, ip_or_cidr, owner, role, criticality, tags_json
                 FROM assets WHERE host = ?1",
                params![asset.host],
                |r| {
                    let crit: String = r.get(5)?;
                    let tj: String = r.get(6)?;
                    Ok(Asset {
                        id: r.get(0)?,
                        host: r.get(1)?,
                        ip_or_cidr: r.get(2)?,
                        owner: r.get(3)?,
                        role: r.get(4)?,
                        criticality: Severity::parse(&crit).unwrap_or(Severity::Medium),
                        tags: serde_json::from_str(&tj).unwrap_or_default(),
                    })
                },
            )
            .map_err(map_sql_err)
    }

    pub fn list_assets(&self) -> Result<Vec<Asset>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, host, ip_or_cidr, owner, role, criticality, tags_json
                 FROM assets ORDER BY host ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let crit: String = r.get(5)?;
                let tj: String = r.get(6)?;
                Ok(Asset {
                    id: r.get(0)?,
                    host: r.get(1)?,
                    ip_or_cidr: r.get(2)?,
                    owner: r.get(3)?,
                    role: r.get(4)?,
                    criticality: Severity::parse(&crit).unwrap_or(Severity::Medium),
                    tags: serde_json::from_str(&tj).unwrap_or_default(),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn upsert_watchlist(
        &self,
        list_kind: &str,
        indicator: &str,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<WatchlistEntry> {
        self.conn
            .execute(
                "INSERT INTO watchlists (list_kind, indicator, note, created_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(list_kind, indicator) DO UPDATE SET note = excluded.note",
                params![list_kind, indicator, note, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        self.conn
            .query_row(
                "SELECT id, list_kind, indicator, note, created_at
                 FROM watchlists WHERE list_kind = ?1 AND indicator = ?2",
                params![list_kind, indicator],
                |r| {
                    let ts: String = r.get(4)?;
                    Ok(WatchlistEntry {
                        id: r.get(0)?,
                        list_kind: r.get(1)?,
                        indicator: r.get(2)?,
                        note: r.get(3)?,
                        created_at: parse_ts_utc(&ts),
                    })
                },
            )
            .map_err(map_sql_err)
    }

    pub fn list_watchlists(&self) -> Result<Vec<WatchlistEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, list_kind, indicator, note, created_at FROM watchlists ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                let ts: String = r.get(4)?;
                Ok(WatchlistEntry {
                    id: r.get(0)?,
                    list_kind: r.get(1)?,
                    indicator: r.get(2)?,
                    note: r.get(3)?,
                    created_at: parse_ts_utc(&ts),
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn upsert_retention_policy(&self, policy: &RetentionPolicy) -> Result<RetentionPolicy> {
        self.conn
            .execute(
                "INSERT INTO retention_policies
                    (source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(source_group) DO UPDATE SET
                    max_age_days = excluded.max_age_days,
                    max_events = excluded.max_events,
                    max_bytes = excluded.max_bytes,
                    schedule_minutes = excluded.schedule_minutes,
                    enabled = excluded.enabled",
                params![
                    policy.source_group,
                    policy.max_age_days.map(i64::from),
                    policy.max_events.map(|v| v as i64),
                    policy.max_bytes.map(|v| v as i64),
                    i64::from(policy.schedule_minutes),
                    i64::from(policy.enabled),
                ],
            )
            .map_err(map_sql_err)?;
        self.get_retention_policy(&policy.source_group)
    }

    pub fn get_retention_policy(&self, source_group: &str) -> Result<RetentionPolicy> {
        self.conn
            .query_row(
                "SELECT id, source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled
                 FROM retention_policies WHERE source_group = ?1",
                params![source_group],
                map_retention_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "retention_policy",
                id: source_group.to_string(),
            })
    }

    pub fn list_retention_policies(&self) -> Result<Vec<RetentionPolicy>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source_group, max_age_days, max_events, max_bytes, schedule_minutes, enabled
                 FROM retention_policies ORDER BY source_group ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt.query_map([], map_retention_row).map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn run_retention(&mut self, now: DateTime<Utc>, dry_run: bool) -> Result<RetentionReport> {
        let policies = self.list_retention_policies()?;
        let mut candidate_ids = std::collections::BTreeSet::new();
        let mut bytes_by_id = BTreeMap::new();

        for policy in policies.into_iter().filter(|p| p.enabled) {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT e.id, e.event_ts_epoch, e.approx_bytes
                     FROM events e
                     JOIN sources s ON s.id = e.source_id
                     WHERE s.source_group = ?1
                     ORDER BY e.event_ts_epoch DESC, e.id DESC",
                )
                .map_err(map_sql_err)?;
            let rows: Vec<(i64, i64, u64)> = collect_rows(
                stmt.query_map(params![policy.source_group], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?.max(0) as u64,
                    ))
                })
                .map_err(map_sql_err)?,
            )?;

            let age_cutoff = policy
                .max_age_days
                .map(|days| (now - Duration::days(i64::from(days))).timestamp());

            let mut running_bytes: u64 = 0;

            for (idx, (id, ts_epoch, approx_bytes)) in (1_u64..).zip(rows) {
                let expired_by_age = age_cutoff.is_some_and(|cut| ts_epoch < cut);
                running_bytes += approx_bytes;
                let over_count = policy.max_events.is_some_and(|max_c| idx > max_c);
                let over_bytes = policy.max_bytes.is_some_and(|max_b| running_bytes > max_b);

                if expired_by_age || over_count || over_bytes {
                    candidate_ids.insert(id);
                    bytes_by_id.insert(id, approx_bytes);
                }
            }
        }

        let event_ids: Vec<i64> = candidate_ids.into_iter().collect();
        let estimated_bytes_freed: u64 = event_ids
            .iter()
            .map(|id| bytes_by_id.get(id).copied().unwrap_or(0))
            .sum();

        let mut deleted_count = 0;
        if !dry_run && !event_ids.is_empty() {
            let tx = self.conn.transaction().map_err(map_sql_err)?;
            for id in &event_ids {
                deleted_count += tx
                    .execute("DELETE FROM events WHERE id = ?1", params![id])
                    .map_err(map_sql_err)?;
            }
            tx.commit().map_err(map_sql_err)?;
        }

        Ok(RetentionReport {
            dry_run,
            event_ids,
            estimated_bytes_freed,
            deleted_count,
        })
    }

    pub fn storage_breakdown(&self) -> Result<StorageBreakdown> {
        let page_count: i64 = self
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        let page_size: i64 = self
            .conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        let freelist_count: i64 = self
            .conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))
            .map_err(map_sql_err)?;

        let events_count = self.table_count("events")?;
        let malformed_count = self.table_count("malformed_events")?;
        let alerts_count = self.table_count("alerts")?;
        let cases_count = self.table_count("cases")?;
        let audit_count = self.table_count("audit_log")?;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.name, COUNT(e.id), COALESCE(SUM(e.approx_bytes), 0)
                 FROM sources s LEFT JOIN events e ON e.source_id = s.id
                 GROUP BY s.id, s.name ORDER BY s.name ASC",
            )
            .map_err(map_sql_err)?;
        let mapped = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?.max(0) as u64,
                    r.get::<_, i64>(2)?.max(0) as u64,
                ))
            })
            .map_err(map_sql_err)?;
        let bytes_by_source = collect_rows(mapped)?;

        Ok(StorageBreakdown {
            database_bytes: (page_count.max(0) * page_size.max(0)) as u64,
            freelist_bytes: (freelist_count.max(0) * page_size.max(0)) as u64,
            events_count,
            malformed_count,
            alerts_count,
            cases_count,
            audit_count,
            bytes_by_source,
        })
    }

    pub(crate) fn table_count(&self, table: &str) -> Result<u64> {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let count: i64 = self
            .conn
            .query_row(&sql, [], |r| r.get(0))
            .map_err(map_sql_err)?;
        Ok(count.max(0) as u64)
    }

    pub fn vacuum(&self) -> Result<()> {
        self.conn.execute_batch("VACUUM;").map_err(map_sql_err)
    }

    pub fn integrity_check(&self) -> Result<String> {
        self.conn
            .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .map_err(map_sql_err)
    }

    pub fn backup_to(&self, dest: impl AsRef<Path>) -> Result<()> {
        let dest_path = dest.as_ref();
        if let Some(parent) = dest_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| LogforgeError::io(parent, &e))?;
            }
        }
        let mut dst_conn = Connection::open(dest_path).map_err(map_sql_err)?;
        let backup = Backup::new(&self.conn, &mut dst_conn).map_err(map_sql_err)?;
        backup
            .run_to_completion(256, StdDuration::from_millis(10), None)
            .map_err(map_sql_err)
    }

    pub fn restore_from(&mut self, src: impl AsRef<Path>) -> Result<()> {
        let src_conn = Connection::open(src.as_ref()).map_err(map_sql_err)?;
        let check: String = src_conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(map_sql_err)?;
        if !check.eq_ignore_ascii_case("ok") {
            return Err(LogforgeError::storage(
                format!("backup integrity check failed: {check}"),
                "Choose an undamaged backup file.",
            ));
        }
        let backup = Backup::new(&src_conn, &mut self.conn).map_err(map_sql_err)?;
        backup
            .run_to_completion(256, StdDuration::from_millis(10), None)
            .map_err(map_sql_err)
    }
}
