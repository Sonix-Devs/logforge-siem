use super::*;

impl SqliteStore {
    #[allow(clippy::too_many_arguments)]
    pub fn create_source(
        &self,
        name: &str,
        kind: SourceKind,
        location: &str,
        glob_pattern: Option<&str>,
        parser: ParserKind,
        timezone: &str,
        rate_limit_lps: u32,
        enabled: bool,
        tags: &[String],
        source_group: &str,
        is_demo: bool,
        now: DateTime<Utc>,
    ) -> Result<Source> {
        if matches!(
            kind,
            SourceKind::TcpSyslog | SourceKind::UdpSyslog | SourceKind::HttpJsonLines
        ) {
            validate_loopback_bind("source.location", location)?;
        }
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        self.conn
            .execute(
                "INSERT INTO sources
                 (name, kind, location, glob_pattern, parser, timezone, rate_limit_lps, enabled, tags_json, source_group, is_demo, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    name,
                    kind.as_str(),
                    location,
                    glob_pattern,
                    parser.as_str(),
                    timezone,
                    i64::from(rate_limit_lps),
                    i64::from(enabled),
                    tags_json,
                    source_group,
                    i64::from(is_demo),
                    now.to_rfc3339(),
                ],
            )
            .map_err(map_sql_err)?;
        let id = self.conn.last_insert_rowid();
        let _ = self.ensure_category_color("source", name, now);
        self.get_source(id)
    }

    pub fn get_source(&self, id: i64) -> Result<Source> {
        self.conn
            .query_row(
                "SELECT id, name, kind, location, glob_pattern, parser, timezone, rate_limit_lps,
                        enabled, tags_json, source_group, is_demo, last_event_at, lines_per_sec,
                        error_count, dropped_count, clock_skew_seconds, created_at
                 FROM sources WHERE id = ?1",
                params![id],
                map_source_row,
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or_else(|| LogforgeError::NotFound {
                kind: "source",
                id: id.to_string(),
            })
    }

    pub fn get_source_by_name(&self, name: &str) -> Result<Option<Source>> {
        self.conn
            .query_row(
                "SELECT id, name, kind, location, glob_pattern, parser, timezone, rate_limit_lps,
                        enabled, tags_json, source_group, is_demo, last_event_at, lines_per_sec,
                        error_count, dropped_count, clock_skew_seconds, created_at
                 FROM sources WHERE name = ?1",
                params![name],
                map_source_row,
            )
            .optional()
            .map_err(map_sql_err)
    }

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, kind, location, glob_pattern, parser, timezone, rate_limit_lps,
                        enabled, tags_json, source_group, is_demo, last_event_at, lines_per_sec,
                        error_count, dropped_count, clock_skew_seconds, created_at
                 FROM sources ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt.query_map([], map_source_row).map_err(map_sql_err)?;
        collect_rows(rows)
    }

    pub fn set_source_enabled(&self, id: i64, enabled: bool) -> Result<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE sources SET enabled = ?1 WHERE id = ?2",
                params![i64::from(enabled), id],
            )
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(LogforgeError::NotFound {
                kind: "source",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn remove_source(&self, id: i64) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM sources WHERE id = ?1", params![id])
            .map_err(map_sql_err)?;
        if changed == 0 {
            return Err(LogforgeError::NotFound {
                kind: "source",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    pub fn record_source_drops(
        &self,
        source_id: i64,
        dropped: u64,
        now: DateTime<Utc>,
    ) -> Result<()> {
        if dropped == 0 {
            return Ok(());
        }
        self.conn
            .execute(
                "UPDATE sources SET dropped_count = dropped_count + ?1 WHERE id = ?2",
                params![dropped as i64, source_id],
            )
            .map_err(map_sql_err)?;
        let bucket = (now.timestamp() / 60) * 60;
        self.conn
            .execute(
                "INSERT INTO ingest_stats (source_id, bucket_epoch, dropped_count)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(source_id, bucket_epoch)
                 DO UPDATE SET dropped_count = dropped_count + excluded.dropped_count",
                params![source_id, bucket, dropped as i64],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn get_source_offset(&self, source_id: i64, file_key: &str) -> Result<u64> {
        let offset: Option<i64> = self
            .conn
            .query_row(
                "SELECT byte_offset FROM source_offsets WHERE source_id = ?1 AND file_key = ?2",
                params![source_id, file_key],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;
        Ok(offset.unwrap_or(0).max(0) as u64)
    }

    pub fn save_source_offset(
        &self,
        source_id: i64,
        file_key: &str,
        file_path: &str,
        byte_offset: u64,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO source_offsets (source_id, file_key, file_path, byte_offset, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(source_id, file_key)
                 DO UPDATE SET file_path = excluded.file_path,
                               byte_offset = excluded.byte_offset,
                               updated_at = excluded.updated_at",
                params![
                    source_id,
                    file_key,
                    file_path,
                    byte_offset as i64,
                    now.to_rfc3339()
                ],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn list_field_mappings(&self, parser: Option<ParserKind>) -> Result<Vec<FieldMapping>> {
        let mut out = Vec::new();
        if let Some(p) = parser {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, parser, raw_field, target_field
                     FROM field_mappings WHERE parser = ?1 ORDER BY id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map(params![p.as_str()], map_field_mapping_row)
                .map_err(map_sql_err)?;
            out.extend(collect_rows(rows)?);
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT id, parser, raw_field, target_field
                     FROM field_mappings ORDER BY parser ASC, id ASC",
                )
                .map_err(map_sql_err)?;
            let rows = stmt
                .query_map([], map_field_mapping_row)
                .map_err(map_sql_err)?;
            out.extend(collect_rows(rows)?);
        }
        Ok(out)
    }

    pub fn upsert_field_mapping(
        &self,
        parser: ParserKind,
        raw_field: &str,
        target_field: &str,
    ) -> Result<FieldMapping> {
        self.conn
            .execute(
                "INSERT INTO field_mappings (parser, raw_field, target_field)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(parser, raw_field)
                 DO UPDATE SET target_field = excluded.target_field",
                params![parser.as_str(), raw_field, target_field],
            )
            .map_err(map_sql_err)?;
        self.conn
            .query_row(
                "SELECT id, parser, raw_field, target_field
                 FROM field_mappings WHERE parser = ?1 AND raw_field = ?2",
                params![parser.as_str(), raw_field],
                map_field_mapping_row,
            )
            .map_err(map_sql_err)
    }
}
