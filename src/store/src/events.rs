use super::*;
use crate::search_summary::{Summary, SummaryRow};

impl SqliteStore {
    pub fn begin_tx(&mut self) -> Result<rusqlite::Transaction<'_>> {
        self.conn.transaction().map_err(map_sql_err)
    }

    pub fn insert_or_dedup_event(
        &self,
        source_id: i64,
        draft: &ParsedEventDraft,
        dedup_hash: &str,
        is_demo: bool,
        ingested_at: DateTime<Utc>,
    ) -> Result<InsertEventOutcome> {
        let existing: Option<(i64, i64)> = self
            .conn
            .query_row(
                "SELECT id, duplicate_count FROM events WHERE dedup_hash = ?1",
                params![dedup_hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(map_sql_err)?;
        if let Some((existing_id, prev_dups)) = existing {
            let next_dups = prev_dups + 1;
            self.conn
                .execute(
                    "UPDATE events SET duplicate_count = ?1 WHERE id = ?2",
                    params![next_dups, existing_id],
                )
                .map_err(map_sql_err)?;
            let bucket = (ingested_at.timestamp() / 60) * 60;
            self.conn
                .execute(
                    "INSERT INTO ingest_stats (source_id, bucket_epoch, duplicate_count)
                     VALUES (?1, ?2, 1)
                     ON CONFLICT(source_id, bucket_epoch)
                     DO UPDATE SET duplicate_count = duplicate_count + 1",
                    params![source_id, bucket],
                )
                .map_err(map_sql_err)?;
            return Ok(InsertEventOutcome::Deduplicated {
                id: existing_id,
                duplicate_count: next_dups as u64,
            });
        }

        let fields_json = serde_json::to_string(&draft.fields).unwrap_or_else(|_| "{}".to_string());
        let redacted_json =
            serde_json::to_string(&draft.redacted_fields).unwrap_or_else(|_| "[]".to_string());
        let approx_bytes =
            (draft.raw_line.len() + draft.message.len() + fields_json.len() + 128) as i64;
        let event_ts_str = draft.event_ts.to_rfc3339();
        let ingested_str = ingested_at.to_rfc3339();

        self.conn
            .execute(
                "INSERT INTO events (
                    source_id, event_ts, event_ts_epoch, ingested_at, original_ts,
                    host, user, src_ip, dst_ip, src_port, dst_port,
                    action, outcome, process, severity, message, fields_json,
                    raw_line, redacted, redacted_fields_json, dedup_hash,
                    duplicate_count, approx_bytes, is_demo
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16, ?17,
                    ?18, ?19, ?20, ?21,
                    0, ?22, ?23
                )",
                params![
                    source_id,
                    event_ts_str,
                    draft.event_ts.timestamp(),
                    ingested_str,
                    draft.original_ts,
                    draft.host,
                    draft.user,
                    draft.src_ip,
                    draft.dst_ip,
                    draft.src_port.map(i64::from),
                    draft.dst_port.map(i64::from),
                    draft.action,
                    draft.outcome,
                    draft.process,
                    draft.severity.as_str(),
                    draft.message,
                    fields_json,
                    draft.raw_line,
                    i64::from(draft.redacted),
                    redacted_json,
                    dedup_hash,
                    approx_bytes,
                    i64::from(is_demo),
                ],
            )
            .map_err(map_sql_err)?;

        let id = self.conn.last_insert_rowid();
        let bucket = (ingested_at.timestamp() / 60) * 60;
        self.conn
            .execute(
                "INSERT INTO ingest_stats (source_id, bucket_epoch, accepted_count)
                 VALUES (?1, ?2, 1)
                 ON CONFLICT(source_id, bucket_epoch)
                 DO UPDATE SET accepted_count = accepted_count + 1",
                params![source_id, bucket],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "UPDATE sources
                 SET last_event_at = ?1, clock_skew_seconds = ?2
                 WHERE id = ?3",
                params![ingested_str, draft.clock_skew_seconds, source_id],
            )
            .map_err(map_sql_err)?;

        if let Some(h) = &draft.host {
            let _ = self.ensure_category_color("host", h, ingested_at);
        }
        if let Some(u) = &draft.user {
            let _ = self.ensure_category_color("user", u, ingested_at);
        }

        Ok(InsertEventOutcome::Inserted { id })
    }

    pub fn insert_batch(
        &mut self,
        source_id: i64,
        items: &[(ParsedEventDraft, String)],
        malformed: &[(String, String)],
        is_demo: bool,
        ingested_at: DateTime<Utc>,
        elapsed_secs: f64,
    ) -> Result<(u64, u64, Vec<(usize, i64)>)> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        let mut inserted_count: u64 = 0;
        let mut duplicate_count: u64 = 0;
        let mut inserted_ids = Vec::with_capacity(items.len());
        let ingested_str = ingested_at.to_rfc3339();
        let bucket = (ingested_at.timestamp() / 60) * 60;
        let mut last_skew: i64 = 0;

        {
            let mut find_dup = tx
                .prepare("SELECT id, duplicate_count FROM events WHERE dedup_hash = ?1")
                .map_err(map_sql_err)?;
            let mut inc_dup = tx
                .prepare("UPDATE events SET duplicate_count = ?1 WHERE id = ?2")
                .map_err(map_sql_err)?;
            let mut ins_ev = tx
                .prepare(
                    "INSERT INTO events (
                        source_id, event_ts, event_ts_epoch, ingested_at, original_ts,
                        host, user, src_ip, dst_ip, src_port, dst_port,
                        action, outcome, process, severity, message, fields_json,
                        raw_line, redacted, redacted_fields_json, dedup_hash,
                        duplicate_count, approx_bytes, is_demo
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5,
                        ?6, ?7, ?8, ?9, ?10, ?11,
                        ?12, ?13, ?14, ?15, ?16, ?17,
                        ?18, ?19, ?20, ?21,
                        0, ?22, ?23
                    )",
                )
                .map_err(map_sql_err)?;

            for (idx, (draft, dedup_hash)) in items.iter().enumerate() {
                last_skew = draft.clock_skew_seconds;
                if let Some((existing_id, prev_dups)) = find_dup
                    .query_row(params![dedup_hash], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                    })
                    .optional()
                    .map_err(map_sql_err)?
                {
                    inc_dup
                        .execute(params![prev_dups + 1, existing_id])
                        .map_err(map_sql_err)?;
                    duplicate_count += 1;
                    continue;
                }

                let fields_json =
                    serde_json::to_string(&draft.fields).unwrap_or_else(|_| "{}".to_string());
                let redacted_json = serde_json::to_string(&draft.redacted_fields)
                    .unwrap_or_else(|_| "[]".to_string());
                let approx_bytes =
                    (draft.raw_line.len() + draft.message.len() + fields_json.len() + 128) as i64;
                ins_ev
                    .execute(params![
                        source_id,
                        draft.event_ts.to_rfc3339(),
                        draft.event_ts.timestamp(),
                        ingested_str,
                        draft.original_ts,
                        draft.host,
                        draft.user,
                        draft.src_ip,
                        draft.dst_ip,
                        draft.src_port.map(i64::from),
                        draft.dst_port.map(i64::from),
                        draft.action,
                        draft.outcome,
                        draft.process,
                        draft.severity.as_str(),
                        draft.message,
                        fields_json,
                        draft.raw_line,
                        i64::from(draft.redacted),
                        redacted_json,
                        dedup_hash,
                        approx_bytes,
                        i64::from(is_demo),
                    ])
                    .map_err(map_sql_err)?;
                inserted_ids.push((idx, tx.last_insert_rowid()));
                inserted_count += 1;
            }

            if !malformed.is_empty() {
                let mut ins_mal = tx
                    .prepare(
                        "INSERT INTO malformed_events (source_id, observed_at, reason, raw_line)
                         VALUES (?1, ?2, ?3, ?4)",
                    )
                    .map_err(map_sql_err)?;
                for (reason, raw) in malformed {
                    ins_mal
                        .execute(params![source_id, ingested_str, reason, raw])
                        .map_err(map_sql_err)?;
                }
            }
        }

        let total_lines = (items.len() + malformed.len()) as f64;
        let lps = if elapsed_secs > 0.0 {
            total_lines / elapsed_secs
        } else {
            total_lines
        };

        tx.execute(
            "INSERT INTO ingest_stats (source_id, bucket_epoch, accepted_count, duplicate_count, malformed_count)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(source_id, bucket_epoch)
             DO UPDATE SET accepted_count = accepted_count + excluded.accepted_count,
                           duplicate_count = duplicate_count + excluded.duplicate_count,
                           malformed_count = malformed_count + excluded.malformed_count",
            params![
                source_id,
                bucket,
                inserted_count as i64,
                duplicate_count as i64,
                malformed.len() as i64
            ],
        )
        .map_err(map_sql_err)?;

        tx.execute(
            "UPDATE sources
             SET last_event_at = ?1,
                 lines_per_sec = ?2,
                 error_count = error_count + ?3,
                 clock_skew_seconds = ?4
             WHERE id = ?5",
            params![
                ingested_str,
                lps,
                malformed.len() as i64,
                last_skew,
                source_id
            ],
        )
        .map_err(map_sql_err)?;

        tx.commit().map_err(map_sql_err)?;
        Ok((inserted_count, duplicate_count, inserted_ids))
    }

    pub fn record_malformed(
        &self,
        source_id: i64,
        observed_at: DateTime<Utc>,
        reason: &str,
        raw_line: &str,
    ) -> Result<i64> {
        self.conn
            .execute(
                "INSERT INTO malformed_events (source_id, observed_at, reason, raw_line)
                 VALUES (?1, ?2, ?3, ?4)",
                params![source_id, observed_at.to_rfc3339(), reason, raw_line],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "UPDATE sources SET error_count = error_count + 1 WHERE id = ?1",
                params![source_id],
            )
            .map_err(map_sql_err)?;
        Ok(id)
    }

    pub fn list_malformed(&self, limit: usize) -> Result<Vec<MalformedEvent>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, source_id, observed_at, reason, raw_line
                 FROM malformed_events ORDER BY id DESC LIMIT ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let ts: String = r.get(2)?;
                Ok(MalformedEvent {
                    id: r.get(0)?,
                    source_id: r.get(1)?,
                    observed_at: parse_ts_utc(&ts),
                    reason: r.get(3)?,
                    raw_line: r.get(4)?,
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn get_event(&self, id: i64) -> Result<NormalizedEvent> {
        self.conn
            .query_row(
                "SELECT id, source_id, event_ts, ingested_at, original_ts,
                        host, user, src_ip, dst_ip, src_port, dst_port,
                        action, outcome, process, severity, message, fields_json,
                        raw_line, redacted, redacted_fields_json, dedup_hash,
                        duplicate_count, is_demo
                 FROM events WHERE id = ?1",
                params![id],
                map_event_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "event",
                id: id.to_string(),
            })
    }

    pub fn get_events_by_ids(&self, ids: &[i64]) -> Result<Vec<NormalizedEvent>> {
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(ev) = self.get_event(*id) {
                out.push(ev);
            }
        }
        Ok(out)
    }

    pub fn search_events(&self, req: &SearchRequest) -> Result<SearchResponse> {
        let compiled = compile_query(&req.query, req.now, req.timezone)?;
        let mut clauses = vec![compiled.where_sql];
        let mut sql_params: Vec<BoundParam> = compiled.params.into_iter().map(BoundParam).collect();

        if let Some(from) = req.from {
            clauses.push("e.event_ts_epoch >= ?".to_string());
            sql_params.push(BoundParam(SqlParam::Int(from.timestamp())));
        }
        if let Some(to) = req.to {
            clauses.push("e.event_ts_epoch <= ?".to_string());
            sql_params.push(BoundParam(SqlParam::Int(to.timestamp())));
        }
        let full_where = clauses.join(" AND ");

        let summary = if req.summary {
            self.scan_summary(&full_where, &sql_params)?
        } else {
            self.count_matches(&full_where, &sql_params)?
        };

        let mut page_params = sql_params;
        page_params.push(BoundParam(SqlParam::Int(req.limit as i64)));
        page_params.push(BoundParam(SqlParam::Int(req.offset as i64)));

        let select_sql = format!(
            "SELECT e.id, e.source_id, e.event_ts, e.ingested_at, e.original_ts,
                    e.host, e.user, e.src_ip, e.dst_ip, e.src_port, e.dst_port,
                    e.action, e.outcome, e.process, e.severity, e.message, e.fields_json,
                    e.raw_line, e.redacted, e.redacted_fields_json, e.dedup_hash,
                    e.duplicate_count, e.is_demo
             FROM events e
             WHERE {full_where}
             ORDER BY e.event_ts_epoch DESC, e.id DESC
             LIMIT ? OFFSET ?"
        );
        let mut stmt = self.conn.prepare(&select_sql).map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params_from_iter(page_params.iter()), map_event_row)
            .map_err(map_sql_err)?;
        let events = collect_rows(rows)?;

        Ok(SearchResponse {
            total_matches: summary.total,
            events,
            histogram: summary.histogram,
            top_hosts: summary.hosts,
            top_users: summary.users,
            top_sources: summary.sources,
            top_severities: summary.severities,
        })
    }

    fn count_matches(&self, full_where: &str, sql_params: &[BoundParam]) -> Result<Summary> {
        let sql = format!("SELECT COUNT(*) FROM events e WHERE {full_where}");
        let total: i64 = self
            .conn
            .query_row(&sql, params_from_iter(sql_params.iter()), |row| row.get(0))
            .map_err(map_sql_err)?;
        Ok(Summary {
            total: total.max(0) as u64,
            ..Summary::default()
        })
    }

    fn scan_summary(&self, full_where: &str, sql_params: &[BoundParam]) -> Result<Summary> {
        let source_names = self.source_names()?;
        let sql = format!(
            "SELECT e.event_ts_epoch / 300 AS bucket,
                    COALESCE(e.host, '(none)') AS host,
                    COALESCE(e.user, '(none)') AS user,
                    e.severity AS severity,
                    e.source_id AS source_id,
                    COUNT(*) AS c
             FROM events e
             WHERE {full_where}
             GROUP BY bucket, host, user, severity, source_id"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params_from_iter(sql_params.iter()), |row| {
                let source_id: i64 = row.get(4)?;
                Ok(SummaryRow {
                    bucket: row.get(0)?,
                    host: row.get(1)?,
                    user: row.get(2)?,
                    severity: row.get(3)?,
                    source: source_names
                        .get(&source_id)
                        .cloned()
                        .unwrap_or_else(|| "(none)".to_string()),
                    count: row.get::<_, i64>(5)? as u64,
                })
            })
            .map_err(map_sql_err)?;
        let mut summary = Summary::default();
        for row in rows {
            summary.add(row.map_err(map_sql_err)?);
        }
        summary.finish();
        Ok(summary)
    }

    fn source_names(&self) -> Result<std::collections::HashMap<i64, String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM sources")
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
            .map_err(map_sql_err)?;
        let mut names = std::collections::HashMap::new();
        for row in rows {
            let (id, name) = row.map_err(map_sql_err)?;
            names.insert(id, name);
        }
        Ok(names)
    }

    pub fn contains_plaintext_anywhere(&self, needle: &str) -> Result<bool> {
        let pattern = format!("%{needle}%");
        let checks = [
            "SELECT EXISTS(SELECT 1 FROM events WHERE raw_line LIKE ?1 OR message LIKE ?1 OR fields_json LIKE ?1 OR COALESCE(user,'') LIKE ?1)",
            "SELECT EXISTS(SELECT 1 FROM malformed_events WHERE raw_line LIKE ?1)",
            "SELECT EXISTS(SELECT 1 FROM alerts WHERE summary LIKE ?1)",
            "SELECT EXISTS(SELECT 1 FROM audit_log WHERE summary LIKE ?1)",
        ];
        for sql in checks {
            let found: i64 = self
                .conn
                .query_row(sql, params![pattern], |r| r.get(0))
                .map_err(map_sql_err)?;
            if found != 0 {
                return Ok(true);
            }
        }
        let fts_phrase = format!("\"{}\"", needle.replace('"', "\"\""));
        let fts_hit: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events_fts WHERE events_fts MATCH ?1",
                params![fts_phrase],
                |r| r.get(0),
            )
            .unwrap_or(0);
        Ok(fts_hit > 0)
    }

    pub fn save_query(
        &self,
        name: &str,
        description: &str,
        query_text: &str,
        tags: &[String],
        now: DateTime<Utc>,
    ) -> Result<SavedQuery> {
        let _ = compile_query(query_text, now, chrono_tz::UTC)?;
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO saved_queries (name, description, query_text, tags_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(name) DO UPDATE SET
                    description = excluded.description,
                    query_text = excluded.query_text,
                    tags_json = excluded.tags_json",
                params![name, description, query_text, tags_json, now.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        self.get_saved_query_by_name(name)
    }

    pub fn get_saved_query_by_name(&self, name: &str) -> Result<SavedQuery> {
        self.conn
            .query_row(
                "SELECT id, name, description, query_text, tags_json, run_count, last_run_at, created_at
                 FROM saved_queries WHERE name = ?1",
                params![name],
                map_saved_query_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "saved_query",
                id: name.to_string(),
            })
    }

    pub fn list_saved_queries(&self) -> Result<Vec<SavedQuery>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, query_text, tags_json, run_count, last_run_at, created_at
                 FROM saved_queries ORDER BY name ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map([], map_saved_query_row)
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn record_saved_query_run(&self, id: i64, now: DateTime<Utc>) -> Result<()> {
        self.conn
            .execute(
                "UPDATE saved_queries SET run_count = run_count + 1, last_run_at = ?1 WHERE id = ?2",
                params![now.to_rfc3339(), id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn delete_saved_query(&self, name: &str) -> Result<()> {
        let n = self
            .conn
            .execute("DELETE FROM saved_queries WHERE name = ?1", params![name])
            .map_err(map_sql_err)?;
        if n == 0 {
            return Err(LogforgeError::NotFound {
                kind: "saved_query",
                id: name.to_string(),
            });
        }
        Ok(())
    }
}
