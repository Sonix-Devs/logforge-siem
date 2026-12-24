use super::*;

impl SqliteStore {
    pub fn append_audit(
        &self,
        now: DateTime<Utc>,
        actor: &str,
        action: &str,
        summary: &str,
    ) -> Result<AuditEntry> {
        let prev_hash: String = self
            .conn
            .query_row(
                "SELECT row_hash FROM audit_log ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)?
            .unwrap_or_else(|| "0".repeat(64));

        let created_str = now.to_rfc3339();
        let next_id: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(id), 0) + 1 FROM audit_log",
                [],
                |row| row.get(0),
            )
            .map_err(map_sql_err)?;

        let row_hash =
            compute_audit_hash(next_id, &created_str, actor, action, summary, &prev_hash);

        self.conn
            .execute(
                "INSERT INTO audit_log (id, created_at, actor, action, summary, prev_hash, row_hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![next_id, created_str, actor, action, summary, prev_hash, row_hash],
            )
            .map_err(map_sql_err)?;

        Ok(AuditEntry {
            id: next_id,
            created_at: now,
            actor: actor.to_string(),
            action: action.to_string(),
            summary: summary.to_string(),
            prev_hash,
            row_hash,
        })
    }

    pub fn verify_audit_chain(&self) -> Result<u64> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, actor, action, summary, prev_hash, row_hash
                 FROM audit_log ORDER BY id ASC",
            )
            .map_err(map_sql_err)?;
        let mut rows = stmt.query([]).map_err(map_sql_err)?;

        let mut expected_prev = "0".repeat(64);
        let mut expected_id: i64 = 1;
        let mut verified_count: u64 = 0;

        while let Some(row) = rows.next().map_err(map_sql_err)? {
            let id: i64 = row.get(0).map_err(map_sql_err)?;
            let created_at: String = row.get(1).map_err(map_sql_err)?;
            let actor: String = row.get(2).map_err(map_sql_err)?;
            let action: String = row.get(3).map_err(map_sql_err)?;
            let summary: String = row.get(4).map_err(map_sql_err)?;
            let prev_hash: String = row.get(5).map_err(map_sql_err)?;
            let row_hash: String = row.get(6).map_err(map_sql_err)?;

            if id != expected_id {
                return Err(LogforgeError::AuditBroken {
                    row_id: expected_id,
                    reason: format!(
                        "missing or reordered audit row (expected id {expected_id}, found {id})"
                    ),
                });
            }
            if prev_hash != expected_prev {
                return Err(LogforgeError::AuditBroken {
                    row_id: id,
                    reason: "prev_hash does not match previous row_hash".to_string(),
                });
            }
            let recomputed =
                compute_audit_hash(id, &created_at, &actor, &action, &summary, &prev_hash);
            if recomputed != row_hash {
                return Err(LogforgeError::AuditBroken {
                    row_id: id,
                    reason: "row_hash mismatch; row fields were modified".to_string(),
                });
            }
            expected_prev = row_hash;
            expected_id += 1;
            verified_count += 1;
        }
        Ok(verified_count)
    }

    pub fn list_audit(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, actor, action, summary, prev_hash, row_hash
                 FROM audit_log ORDER BY id DESC LIMIT ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let ts_str: String = r.get(1)?;
                Ok(AuditEntry {
                    id: r.get(0)?,
                    created_at: parse_ts_utc(&ts_str),
                    actor: r.get(2)?,
                    action: r.get(3)?,
                    summary: r.get(4)?,
                    prev_hash: r.get(5)?,
                    row_hash: r.get(6)?,
                })
            })
            .map_err(map_sql_err)?;
        collect_rows(rows)
    }
}
