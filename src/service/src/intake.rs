use super::*;

impl LogforgeService {
    #[allow(clippy::too_many_arguments)]
    pub fn add_source(
        &self,
        actor: &str,
        name: &str,
        kind: SourceKind,
        location: &str,
        glob_pattern: Option<&str>,
        parser: ParserKind,
        timezone: &str,
        rate_limit_lps: u32,
        tags: &[String],
        source_group: &str,
    ) -> Result<Source> {
        if timezone.parse::<Tz>().is_err() && !timezone.eq_ignore_ascii_case("UTC") {
            return Err(LogforgeError::validation(
                "source.timezone",
                format!("unknown timezone '{timezone}'"),
                "Provide a valid IANA zone name such as 'UTC' or 'Europe/Athens'.",
            ));
        }
        let now = self.now();
        let guard = self.lock()?;
        let enabled = !matches!(
            kind,
            SourceKind::TcpSyslog | SourceKind::UdpSyslog | SourceKind::HttpJsonLines
        );
        let src = guard.store.create_source(
            name,
            kind,
            location,
            glob_pattern,
            parser,
            timezone,
            rate_limit_lps,
            enabled,
            tags,
            source_group,
            false,
            now,
        )?;
        guard.store.append_audit(
            now,
            actor,
            "source.add",
            &format!("added source '{}' ({})", src.name, src.kind.as_str()),
        )?;
        Ok(src)
    }

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        self.lock()?.store.list_sources()
    }

    pub fn get_source(&self, id: i64) -> Result<Source> {
        self.lock()?.store.get_source(id)
    }

    pub fn set_source_enabled(&self, actor: &str, id: i64, enabled: bool) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.set_source_enabled(id, enabled)?;
        guard.store.append_audit(
            now,
            actor,
            if enabled {
                "source.enable"
            } else {
                "source.disable"
            },
            &format!("source #{id} enabled={enabled}"),
        )?;
        Ok(())
    }

    pub fn remove_source(&self, actor: &str, id: i64) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.remove_source(id)?;
        guard.store.append_audit(
            now,
            actor,
            "source.remove",
            &format!("removed source #{id}"),
        )?;
        Ok(())
    }

    pub fn test_parser_lines(
        &self,
        parser: Option<ParserKind>,
        lines: &[&str],
    ) -> Result<(
        FormatGuess,
        Vec<std::result::Result<ParsedEventDraft, String>>,
    )> {
        let now = self.now();
        let guess = detect_format(lines);
        let chosen = parser.unwrap_or(guess.parser);
        let guard = self.lock()?;
        let ctx = build_parse_context(&guard, chrono_tz::UTC, None, now)?;
        let mut previews = Vec::with_capacity(lines.len());
        for line in lines {
            previews.push(parse_and_normalize(chosen, line, &ctx).map_err(|e| e.to_string()));
        }
        Ok((guess, previews))
    }

    pub fn ingest_file(
        &self,
        actor: &str,
        path: &Path,
        source_name: Option<&str>,
        parser_override: Option<ParserKind>,
        tail_resume: bool,
    ) -> Result<IngestSummary> {
        let now = self.now();
        let canon = path.to_string_lossy().to_string();

        let initial_read = read_file_from_offset(path, 0)?;
        let sample_refs: Vec<&str> = initial_read
            .lines
            .iter()
            .take(25)
            .map(String::as_str)
            .collect();
        let detected = detect_format(&sample_refs).parser;

        let source = {
            let guard = self.lock()?;
            let sname = source_name.map(ToString::to_string).unwrap_or_else(|| {
                format!(
                    "file:{}",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("input")
                )
            });
            if let Some(existing) = guard.store.get_source_by_name(&sname)? {
                existing
            } else {
                let kind = if tail_resume {
                    SourceKind::FileTail
                } else {
                    SourceKind::FileBatch
                };
                guard.store.create_source(
                    &sname,
                    kind,
                    &canon,
                    None,
                    parser_override.unwrap_or(detected),
                    &guard.config.default_timezone.clone(),
                    guard.config.default_rate_limit_lps,
                    true,
                    &[],
                    "default",
                    false,
                    now,
                )?
            }
        };

        let saved_offset = if tail_resume {
            self.lock()?.store.get_source_offset(source.id, &canon)?
        } else {
            0
        };

        let tail_res = if saved_offset == 0 {
            initial_read
        } else {
            read_file_from_offset(path, saved_offset)?
        };
        let active_parser = parser_override.unwrap_or(source.parser);
        let summary = self.ingest_lines_internal(
            source.id,
            active_parser,
            &source.timezone,
            &tail_res.lines,
            tail_res.file_mtime,
            false,
        )?;

        {
            let guard = self.lock()?;
            if tail_resume {
                guard.store.save_source_offset(
                    source.id,
                    &canon,
                    &canon,
                    tail_res.new_offset,
                    now,
                )?;
            }
            guard.store.append_audit(
                now,
                actor,
                "ingest.file",
                &format!(
                    "ingested '{}' (inserted={}, dup={}, malformed={})",
                    path.display(),
                    summary.inserted_events,
                    summary.duplicate_events,
                    summary.malformed_events
                ),
            )?;
        }
        Ok(summary)
    }

    pub fn ingest_directory(
        &self,
        actor: &str,
        dir: &Path,
        glob_pattern: &str,
        parser_override: Option<ParserKind>,
    ) -> Result<IngestSummary> {
        let files = expand_directory_glob(dir, glob_pattern)?;
        let mut total = IngestSummary::default();
        for f in files {
            let sub = self.ingest_file(actor, &f, None, parser_override, true)?;
            total.lines_read += sub.lines_read;
            total.inserted_events += sub.inserted_events;
            total.duplicate_events += sub.duplicate_events;
            total.malformed_events += sub.malformed_events;
            total.dropped_events += sub.dropped_events;
            total.alerts_raised += sub.alerts_raised;
        }
        Ok(total)
    }

    pub fn intake_sender(&self) -> Result<IntakeSender> {
        Ok(self.lock()?.intake_tx.clone())
    }

    pub fn drain_intake_queue(&self) -> Result<IngestSummary> {
        let now = self.now();
        let (items, drops) = {
            let guard = self.lock()?;
            let mut batch = Vec::new();
            while let Some(item) = guard.intake_rx.try_recv() {
                batch.push(item);
            }
            let drops = guard.intake_tx.drain_dropped_counts();
            (batch, drops)
        };

        let mut total = IngestSummary::default();
        {
            let guard = self.lock()?;
            for (src_id, count) in drops {
                guard.store.record_source_drops(src_id, count, now)?;
                total.dropped_events += count;
                if count > 0
                    && !is_within_quiet_hours(
                        now,
                        guard.config.quiet_hours_start,
                        guard.config.quiet_hours_end,
                    )
                {
                    let (title, summary) = sanitize_notification_text(
                        "ingest_drop",
                        Severity::High,
                        &format!("source #{src_id} dropped {count} lines"),
                        Some(src_id),
                    );
                    let _ = guard.store.push_notification(
                        "ingest_drop",
                        Severity::High,
                        &title,
                        &summary,
                        Some("source"),
                        Some(src_id),
                        &format!("drop:{src_id}"),
                        now,
                    )?;
                }
            }
        }

        let mut by_source: std::collections::BTreeMap<i64, Vec<RawIntakeItem>> =
            std::collections::BTreeMap::new();
        for item in items {
            by_source.entry(item.source_id).or_default().push(item);
        }

        for (src_id, group) in by_source {
            let src = self.get_source(src_id)?;
            let mtime = group.first().and_then(|g| g.file_mtime);
            let lines: Vec<String> = group.into_iter().map(|g| g.line).collect();
            let sub = self.ingest_lines_internal(
                src.id,
                src.parser,
                &src.timezone,
                &lines,
                mtime,
                src.is_demo,
            )?;
            total.lines_read += sub.lines_read;
            total.inserted_events += sub.inserted_events;
            total.duplicate_events += sub.duplicate_events;
            total.malformed_events += sub.malformed_events;
            total.alerts_raised += sub.alerts_raised;
        }

        Ok(total)
    }

    pub(crate) fn ingest_lines_internal(
        &self,
        source_id: i64,
        parser: ParserKind,
        tz_name: &str,
        lines: &[String],
        file_mtime: Option<DateTime<Utc>>,
        is_demo: bool,
    ) -> Result<IngestSummary> {
        let start = Instant::now();
        let now = self.now();
        let tz: Tz = tz_name.parse().unwrap_or(chrono_tz::UTC);

        let mut guard = self.lock()?;
        let ctx = build_parse_context(&guard, tz, file_mtime, now)?;
        let bucket_secs = guard.config.dedup_bucket_seconds;
        let raw_limit = guard.config.raw_line_limit_bytes;

        let mut parsed_batch = Vec::with_capacity(lines.len());
        let mut malformed_batch = Vec::new();

        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            match parse_and_normalize(parser, line, &ctx) {
                Ok(draft) => {
                    let hash = compute_dedup_hash(source_id, &draft, bucket_secs);
                    parsed_batch.push((draft, hash));
                }
                Err(err) => {
                    let (scrubbed, _) = guard.redactor.scrub_text(line);
                    let truncated = logforge_parse::parsers::truncate_utf8(&scrubbed, raw_limit);
                    malformed_batch.push((err.to_string(), truncated));
                }
            }
        }

        let elapsed = start.elapsed().as_secs_f64();
        let lines_read = (parsed_batch.len() + malformed_batch.len()) as u64;
        let malformed_count = malformed_batch.len() as u64;

        let (inserted_count, dup_count, inserted_ids) = guard.store.insert_batch(
            source_id,
            &parsed_batch,
            &malformed_batch,
            is_demo,
            now,
            elapsed,
        )?;

        let mut alerts_raised = 0u64;
        for (batch_idx, ev_id) in inserted_ids {
            let (draft, dedup_hash) = &parsed_batch[batch_idx];
            let ev = NormalizedEvent {
                id: ev_id,
                source_id,
                event_ts: draft.event_ts,
                ingested_at: now,
                original_ts: draft.original_ts.clone(),
                host: draft.host.clone(),
                user: draft.user.clone(),
                src_ip: draft.src_ip.clone(),
                dst_ip: draft.dst_ip.clone(),
                src_port: draft.src_port,
                dst_port: draft.dst_port,
                action: draft.action.clone(),
                outcome: draft.outcome.clone(),
                process: draft.process.clone(),
                severity: draft.severity,
                message: draft.message.clone(),
                fields: draft.fields.clone(),
                raw_line: draft.raw_line.clone(),
                redacted: draft.redacted,
                redacted_fields: draft.redacted_fields.clone(),
                dedup_hash: dedup_hash.clone(),
                duplicate_count: 0,
                is_demo,
            };
            let hits = guard.engine.evaluate_event(&ev);
            for hit in hits {
                if handle_fired_detection(&mut guard, &hit, is_demo, now)? {
                    alerts_raised += 1;
                }
            }
        }

        for (rule_id, state_json) in guard.engine.export_states() {
            guard.store.save_rule_state(rule_id, &state_json, now)?;
        }

        Ok(IngestSummary {
            lines_read,
            inserted_events: inserted_count,
            duplicate_events: dup_count,
            malformed_events: malformed_count,
            dropped_events: 0,
            alerts_raised,
        })
    }

    pub fn search(
        &self,
        query: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        tz_name: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<SearchResponse> {
        let now = self.now();
        let guard = self.lock()?;
        let tz: Tz = tz_name
            .unwrap_or(&guard.config.default_timezone)
            .parse()
            .unwrap_or(chrono_tz::UTC);
        guard.store.search_events(&SearchRequest {
            query: if query.trim().is_empty() {
                "*".to_string()
            } else {
                query.to_string()
            },
            from,
            to,
            timezone: tz,
            limit: limit.clamp(1, 10_000),
            offset,
            now,
            summary: true,
        })
    }

    pub fn event_by_id(&self, id: i64) -> Result<Option<NormalizedEvent>> {
        let guard = self.lock()?;
        match guard.store.get_event(id) {
            Ok(event) => Ok(Some(event)),
            Err(LogforgeError::NotFound { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn save_query(
        &self,
        actor: &str,
        name: &str,
        description: &str,
        query_text: &str,
        tags: &[String],
    ) -> Result<SavedQuery> {
        let now = self.now();
        let guard = self.lock()?;
        let sq = guard
            .store
            .save_query(name, description, query_text, tags, now)?;
        guard
            .store
            .append_audit(now, actor, "query.save", &format!("saved query '{name}'"))?;
        Ok(sq)
    }

    pub fn list_saved_queries(&self) -> Result<Vec<SavedQuery>> {
        self.lock()?.store.list_saved_queries()
    }

    pub fn run_saved_query(&self, name: &str, limit: usize) -> Result<SearchResponse> {
        let now = self.now();
        let sq = {
            let guard = self.lock()?;
            let q = guard.store.get_saved_query_by_name(name)?;
            guard.store.record_saved_query_run(q.id, now)?;
            q
        };
        self.search(&sq.query_text, None, None, None, limit, 0)
    }

    pub fn delete_saved_query(&self, actor: &str, name: &str) -> Result<()> {
        let now = self.now();
        let guard = self.lock()?;
        guard.store.delete_saved_query(name)?;
        guard.store.append_audit(
            now,
            actor,
            "query.delete",
            &format!("deleted query '{name}'"),
        )?;
        Ok(())
    }

    pub fn list_field_mappings(&self, parser: Option<ParserKind>) -> Result<Vec<FieldMapping>> {
        self.lock()?.store.list_field_mappings(parser)
    }

    pub fn upsert_field_mapping(
        &self,
        actor: &str,
        parser: ParserKind,
        raw_field: &str,
        target_field: &str,
    ) -> Result<FieldMapping> {
        let now = self.now();
        let guard = self.lock()?;
        let fm = guard
            .store
            .upsert_field_mapping(parser, raw_field, target_field)?;
        guard.store.append_audit(
            now,
            actor,
            "schema.map_field",
            &format!("{}:{raw_field}->{target_field}", parser.as_str()),
        )?;
        Ok(fm)
    }

    pub fn list_malformed_events(&self, limit: usize) -> Result<Vec<MalformedEvent>> {
        self.lock()?.store.list_malformed(limit)
    }
}

pub(crate) fn build_parse_context(
    state: &ServiceState,
    tz: Tz,
    file_mtime: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<ParseContext> {
    let mappings = state.store.list_field_mappings(None)?;
    let assets = state.store.list_assets()?;
    let watchlists = state.store.list_watchlists()?;
    let default_cidrs = vec![
        ("10.0.0.0/8".to_string(), vec!["internal".to_string()]),
        ("172.16.0.0/12".to_string(), vec!["internal".to_string()]),
        ("192.168.0.0/16".to_string(), vec!["internal".to_string()]),
    ];
    Ok(ParseContext {
        source_tz: tz,
        file_mtime,
        reference_now: now,
        raw_line_limit: state.config.raw_line_limit_bytes,
        mappings,
        redactor: state.redactor.clone(),
        enricher: LocalEnricher::new(assets, default_cidrs, watchlists),
    })
}

pub(crate) fn reload_engine(state: &mut ServiceState) -> Result<()> {
    let rules = state.store.list_rules()?;
    let states = state.store.load_all_rule_states()?;
    state.engine.load_rules(&rules, &states)
}

pub(crate) fn handle_fired_detection(
    state: &mut ServiceState,
    hit: &FiredDetection,
    is_demo: bool,
    now: DateTime<Utc>,
) -> Result<bool> {
    if state
        .store
        .is_suppressed(hit.rule_id, &hit.group_key, hit.fired_at)?
    {
        return Ok(false);
    }
    let (alert, is_new) = state.store.raise_or_merge_alert(
        hit.rule_id,
        &hit.rule_name,
        &hit.group_key,
        hit.severity,
        hit.suppression_seconds,
        &hit.event_ids,
        &hit.reason,
        is_demo,
        hit.fired_at,
    )?;

    if is_new
        && !is_within_quiet_hours(
            now,
            state.config.quiet_hours_start,
            state.config.quiet_hours_end,
        )
    {
        let (title, summary) = sanitize_notification_text(
            "alert_fired",
            alert.severity,
            &format!("{} ({})", alert.rule_name, alert.group_key),
            Some(alert.id),
        );
        let _ = state.store.push_notification(
            "alert_fired",
            alert.severity,
            &title,
            &summary,
            Some("alert"),
            Some(alert.id),
            &format!("alert:{}:{}", alert.rule_id, alert.group_key),
            now,
        )?;
    }
    Ok(is_new)
}
