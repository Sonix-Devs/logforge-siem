# Database Schema

![Twelve table families in three groups: ingestion and parsers, event store and rules, alerts, cases, and audit](images/data-model.svg)
*Twelve of the 30 tables, grouped by what writes them; foreign keys and joins between groups are labelled on the arrows.*

All data resides in one SQLite database with `PRAGMA foreign_keys = ON` and `PRAGMA journal_mode = WAL`. Schema migrations live in `src/store/migrations/` (`0001_initial.sql`) and are never edited after release.

## Tables (30 application tables + `schema_migrations`)

1. `sources` — configured file, directory, and loopback sources plus health metrics.
2. `parsers` — built-in parser catalog and sample lines.
3. `field_mappings` — per-parser custom raw-to-schema field mappings.
4. `events` — normalized events (`host`, `user`, `src_ip`, `dst_ip`, `src_port`, `dst_port`, `action`, `outcome`, `process`, `severity`, `message`, `fields_json`, `redacted`, `dedup_hash`, `duplicate_count`).
5. `events_fts` — external-content SQLite FTS5 index synchronized via `AFTER INSERT/UPDATE/DELETE` triggers.
6. `malformed_events` — lines rejected by parsers with timestamp, source, reason, and truncated scrubbed text.
7. `ingest_stats` — 1-minute bucketed counters for accepted, duplicate, malformed, and dropped lines.
8. `source_offsets` — saved byte offsets per `(source_id, file_key)` for restart-safe tailing.
9. `saved_queries` — named queries with tags and run counters.
10. `rules` — correlation rules with severity, JSON logic, suppression window, and ATT&CK IDs.
11. `rule_versions` — immutable version snapshots recorded whenever a rule changes.
12. `rule_state` — persisted correlation windows per `rule_id`.
13. `suppressions` — allowlist suppressions with reason and expiration timestamp.
14. `alerts` — deduplicated raised alerts with lifecycle status and close reason.
15. `alert_events` — many-to-many join linking alerts to matching event IDs.
16. `alert_notes` — analyst notes on alerts.
17. `cases` — investigation cases with status, severity, owner, and state transition history.
18. `case_alerts` — alerts linked to a case.
19. `case_notes` — analyst notes on cases.
20. `case_tasks` — checklist items on cases.
21. `assets` — local host inventory (`owner`, `role`, `criticality`, `ip_or_cidr`).
22. `watchlists` — local allow, deny, and watchlist indicators.
23. `retention_policies` — per-group age, count, and byte retention rules.
24. `dashboards` — custom dashboard definitions.
25. `dashboard_panels` — ordered panels inside custom dashboards.
26. `notifications` — in-app and notifier queue items.
27. `notification_rules` — severity thresholds and deduplication windows per event type.
28. `category_colors` — persistent entity colour assignments (`source`, `host`, `rule`, `user`).
29. `audit_log` — SHA-256 hash-chained audit trail (`prev_hash`, `row_hash`).
30. `settings` — validated JSON settings store.

## Justified indexes

- `idx_events_ts_epoch(event_ts_epoch DESC, id DESC)`: accelerates time-ordered search pagination and 24-hour overview histograms.
- `idx_events_source_ts`, `idx_events_host_ts`, `idx_events_user_ts`, `idx_events_src_ip_ts`, `idx_events_severity_ts`: accelerate faceted filtering and entity pivots.
- `idx_alerts_rule_key(rule_id, group_key, last_seen_epoch DESC)`: accelerates suppression-window alert deduplication.
- `idx_alerts_status_sev(status, severity, last_seen_epoch DESC)`: accelerates the triage alert queue.
- `idx_notifications_unread(is_read, created_epoch DESC)`: accelerates unread bell count and notifier polling.
