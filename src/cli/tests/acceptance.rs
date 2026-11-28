//! End-to-end integration tests verifying all 12 Acceptance Criteria (Section 4)
//! plus the cross-frontend CLI / TUI / GUI capability matrix test.

use chrono::{Duration, TimeZone, Utc};
use clap::Parser;
use logforge_cli::{execute_cli, Cli, CLI_CAPABILITIES};
use logforge_core::*;
use logforge_ingest::RawIntakeItem;
use logforge_report::ExportFormat;
use logforge_service::LogforgeService;
use logforge_tui::{TuiApp, TUI_CAPABILITIES};
use logforge_ui::NAV_ITEMS;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

// AC-1: Ingesting a 100,000-line synthetic file twice stores each event once and reports the duplicate count.
#[test]
fn ac01_ingest_100k_synthetic_file_twice_deduplicates_all() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let clock = Arc::new(FixedClock::new(t0));
    let svc = LogforgeService::in_memory_with_clock(clock).unwrap();

    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    {
        let mut buf = std::io::BufWriter::new(&mut tmp);
        for i in 0..100_000_u32 {
            writeln!(
                buf,
                "ts=2026-06-01T12:00:00Z host=node01 user=svc action=heartbeat outcome=success seq={i}"
            )
            .unwrap();
        }
        buf.flush().unwrap();
    }

    let first = svc
        .ingest_file(
            "test",
            tmp.path(),
            Some("synth-100k"),
            Some(ParserKind::KeyValue),
            false,
        )
        .unwrap();
    assert_eq!(first.inserted_events, 100_000);
    assert_eq!(first.duplicate_events, 0);

    let second = svc
        .ingest_file(
            "test",
            tmp.path(),
            Some("synth-100k"),
            Some(ParserKind::KeyValue),
            false,
        )
        .unwrap();
    assert_eq!(second.inserted_events, 0);
    assert_eq!(second.duplicate_events, 100_000);

    let ov = svc.overview().unwrap();
    assert_eq!(ov.total_events, 100_000);
}

// AC-2: A malformed line is stored in malformed_events with a reason and never stops ingestion.
#[test]
fn ac02_malformed_line_stored_with_reason_without_stopping_ingestion() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        tmp,
        "{{\"ts\":\"2026-06-01T12:00:00Z\",\"host\":\"h1\",\"message\":\"valid 1\"}}"
    )
    .unwrap();
    writeln!(tmp, "{{corrupted json line <<<").unwrap();
    writeln!(
        tmp,
        "{{\"ts\":\"2026-06-01T12:00:01Z\",\"host\":\"h1\",\"message\":\"valid 2\"}}"
    )
    .unwrap();
    tmp.flush().unwrap();

    let sum = svc
        .ingest_file(
            "test",
            tmp.path(),
            Some("mixed-json"),
            Some(ParserKind::JsonLines),
            false,
        )
        .unwrap();
    assert_eq!(sum.inserted_events, 2);
    assert_eq!(sum.malformed_events, 1);

    let mal = svc.list_malformed_events(10).unwrap();
    assert_eq!(mal.len(), 1);
    assert!(mal[0].reason.contains("invalid JSON"));
}

// AC-3: The same instant written in three timezone formats normalizes to one UTC value.
#[test]
fn ac03_three_timezone_formats_normalize_to_single_utc_instant() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 13, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        tmp,
        "{{\"ts\":\"2026-06-01T12:00:00Z\",\"host\":\"a\",\"message\":\"zulu\"}}"
    )
    .unwrap();
    writeln!(
        tmp,
        "{{\"ts\":\"2026-06-01T15:00:00+03:00\",\"host\":\"b\",\"message\":\"offset\"}}"
    )
    .unwrap();
    writeln!(
        tmp,
        "{{\"ts\":\"2026-06-01 08:00:00 America/New_York\",\"host\":\"c\",\"message\":\"iana\"}}"
    )
    .unwrap();
    tmp.flush().unwrap();

    svc.ingest_file(
        "test",
        tmp.path(),
        Some("tz-test"),
        Some(ParserKind::JsonLines),
        false,
    )
    .unwrap();

    let res = svc.search("*", None, None, None, 10, 0).unwrap();
    assert_eq!(res.events.len(), 3);
    let expected = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    for ev in res.events {
        assert_eq!(ev.event_ts, expected);
    }
}

// AC-4: A redacted field is marked redacted in search results and the original value is not in the database.
#[test]
fn ac04_redacted_secret_is_marked_and_absent_everywhere_in_database_and_exports() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

    let secret = "SuperSecretTokenValue987654";
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        tmp,
        "{{\"ts\":\"2026-06-01T12:00:00Z\",\"host\":\"api01\",\"message\":\"Auth header Bearer {secret} password=MyTopSecretPwd42\"}}"
    )
    .unwrap();
    tmp.flush().unwrap();

    svc.ingest_file(
        "test",
        tmp.path(),
        Some("redact-src"),
        Some(ParserKind::JsonLines),
        false,
    )
    .unwrap();

    let res = svc
        .search("redacted:true", None, None, None, 10, 0)
        .unwrap();
    assert_eq!(res.events.len(), 1);
    assert!(res.events[0].redacted);
    assert!(!res.events[0].redacted_fields.is_empty());

    assert!(!svc.contains_plaintext_anywhere(secret).unwrap());
    assert!(!svc.contains_plaintext_anywhere("MyTopSecretPwd42").unwrap());

    let csv_export = svc.export_events_view(&res.events, true).unwrap();
    assert!(!csv_export.contains(secret));
}

// AC-5: A threshold rule fires exactly once for a burst and again only after the window passes.
#[test]
fn ac05_threshold_rule_fires_once_for_burst_and_again_after_window() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let clock = Arc::new(FixedClock::new(t0));
    let svc = LogforgeService::in_memory_with_clock(clock).unwrap();

    let mut burst1 = tempfile::NamedTempFile::new().unwrap();
    for i in 0..8 {
        let ts = (t0 + Duration::seconds(i * 5)).to_rfc3339();
        writeln!(
            burst1,
            "<38>1 {ts} srv01 sshd 100 - - Failed password for root from 198.51.100.9 port 400{i} ssh2"
        )
        .unwrap();
    }
    burst1.flush().unwrap();

    let s1 = svc
        .ingest_file(
            "test",
            burst1.path(),
            Some("ssh-b1"),
            Some(ParserKind::Rfc5424),
            false,
        )
        .unwrap();
    assert_eq!(s1.alerts_raised, 1);

    // Second burst after 600s (> 120s window and >= 300s suppression)
    let mut burst2 = tempfile::NamedTempFile::new().unwrap();
    for i in 0..5 {
        let ts = (t0 + Duration::seconds(600 + i * 5)).to_rfc3339();
        writeln!(
            burst2,
            "<38>1 {ts} srv01 sshd 100 - - Failed password for root from 198.51.100.9 port 500{i} ssh2"
        )
        .unwrap();
    }
    burst2.flush().unwrap();

    // Close first alert so suppression check tests fresh firing cleanly
    let open = svc.list_alerts(None).unwrap();
    svc.close_alerts("test", &[open[0].id], "handled").unwrap();

    let s2 = svc
        .ingest_file(
            "test",
            burst2.path(),
            Some("ssh-b1"),
            Some(ParserKind::Rfc5424),
            false,
        )
        .unwrap();
    assert_eq!(s2.alerts_raised, 1);
}

// AC-6: A sequence rule fires only when the steps occur in order within the window.
#[test]
fn ac06_sequence_rule_fires_only_in_order_within_window() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

    // Reversed order (success before failure) must NOT trigger "SSH Failure Followed by Success"
    let mut wrong_order = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        wrong_order,
        "<86>1 2026-06-01T12:00:00Z srv01 sshd 10 - - Accepted password for bob from 198.51.100.44 port 5000 ssh2"
    )
    .unwrap();
    writeln!(
        wrong_order,
        "<38>1 2026-06-01T12:00:10Z srv01 sshd 11 - - Failed password for bob from 198.51.100.44 port 5001 ssh2"
    )
    .unwrap();
    wrong_order.flush().unwrap();

    svc.ingest_file(
        "test",
        wrong_order.path(),
        Some("seq-src"),
        Some(ParserKind::Rfc5424),
        false,
    )
    .unwrap();
    assert!(svc.list_alerts(None).unwrap().is_empty());

    // Now supply success after the failure within 10 minutes -> sequence completes and fires
    let mut step2 = tempfile::NamedTempFile::new().unwrap();
    writeln!(
        step2,
        "<86>1 2026-06-01T12:01:00Z srv01 sshd 12 - - Accepted password for bob from 198.51.100.44 port 5002 ssh2"
    )
    .unwrap();
    step2.flush().unwrap();

    svc.ingest_file(
        "test",
        step2.path(),
        Some("seq-src"),
        Some(ParserKind::Rfc5424),
        false,
    )
    .unwrap();
    let alerts = svc.list_alerts(None).unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].rule_name, "SSH Failure Followed by Success");
}

// AC-7: With the queue full and the drop policy on, the drop counter equals the number of lines lost.
#[test]
fn ac07_full_queue_with_drop_policy_records_exact_lost_lines() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

    let mut cfg = svc.get_config().unwrap();
    cfg.queue_capacity = 5;
    cfg.drop_policy = DropPolicy::DropNewest;
    svc.update_config("test", cfg).unwrap();

    let src = svc
        .add_source(
            "test",
            "bounded-src",
            SourceKind::FileBatch,
            "/tmp/none",
            None,
            ParserKind::KeyValue,
            "UTC",
            10_000,
            &[],
            "default",
        )
        .unwrap();

    let sender = svc.intake_sender().unwrap();
    for i in 0..12 {
        sender
            .submit(RawIntakeItem {
                source_id: src.id,
                line: format!("ts=2026-06-01T12:00:00Z host=h1 seq={i}"),
                file_mtime: None,
            })
            .unwrap();
    }

    let summary = svc.drain_intake_queue().unwrap();
    assert_eq!(summary.inserted_events, 5);
    assert_eq!(summary.dropped_events, 7);
    assert_eq!(svc.get_source(src.id).unwrap().dropped_count, 7);
}

// AC-8: audit verify fails after one audit row is edited by hand.
#[test]
fn ac08_audit_verify_fails_after_manual_row_tampering() {
    let dir = tempfile::tempdir().unwrap();
    let db_file = dir.path().join("tamper.db");

    {
        let svc = LogforgeService::open(&db_file).unwrap();
        svc.save_query("cli", "q1", "desc", "host:web01", &[])
            .unwrap();
        svc.save_query("cli", "q2", "desc", "severity:high", &[])
            .unwrap();
        assert_eq!(svc.verify_audit().unwrap(), 2);
    }

    // Tamper directly with row 1 in SQLite outside the application
    {
        let raw_conn = rusqlite::Connection::open(&db_file).unwrap();
        raw_conn
            .execute(
                "UPDATE audit_log SET summary = 'tampered summary' WHERE id = 1",
                [],
            )
            .unwrap();
    }

    let svc2 = LogforgeService::open(&db_file).unwrap();
    let err = svc2.verify_audit().unwrap_err();
    assert!(matches!(err, LogforgeError::AuditBroken { row_id: 1, .. }));
}

// AC-9: A restart in the middle of a correlation window does not lose the window.
#[test]
fn ac09_restart_mid_correlation_window_preserves_window() {
    let dir = tempfile::tempdir().unwrap();
    let db_file = dir.path().join("persist_window.db");

    let f1 = dir.path().join("part1.log");
    std::fs::write(
        &f1,
        "<38>1 2026-06-01T12:00:00Z bastion sshd 1 - - Failed password for admin from 203.0.113.88 port 5100 ssh2\n",
    )
    .unwrap();

    {
        let svc1 = LogforgeService::open(&db_file).unwrap();
        svc1.ingest_file("cli", &f1, Some("ssh"), Some(ParserKind::Rfc5424), false)
            .unwrap();
        assert!(svc1.list_alerts(None).unwrap().is_empty());
    }

    // Reopen fresh process/service instance from disk and complete sequence step 2
    let f2 = dir.path().join("part2.log");
    std::fs::write(
        &f2,
        "<86>1 2026-06-01T12:02:00Z bastion sshd 2 - - Accepted password for admin from 203.0.113.88 port 5101 ssh2\n",
    )
    .unwrap();

    let svc2 = LogforgeService::open(&db_file).unwrap();
    svc2.ingest_file("cli", &f2, Some("ssh"), Some(ParserKind::Rfc5424), false)
        .unwrap();
    let alerts = svc2.list_alerts(None).unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].rule_name, "SSH Failure Followed by Success");
}

// AC-10: A search query with SQL metacharacters returns results or a parse error and never alters the database.
#[test]
fn ac10_search_with_sql_metacharacters_never_alters_database() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    svc.load_demo_data("test").unwrap();
    let before = svc.overview().unwrap().total_events;
    assert!(before > 100);

    let hostile_queries = [
        "host:\"'; DROP TABLE events; --\"",
        "\"1=1; DELETE FROM events; --\"",
        "user:admin' OR '1'='1",
        "message:*%;DROP TABLE audit_log;--*",
        "'); DELETE FROM rules; --",
    ];
    for q in hostile_queries {
        let _ = svc.search(q, None, None, None, 50, 0);
    }

    assert_eq!(svc.overview().unwrap().total_events, before);
    assert!(svc.verify_audit().is_ok());
}

// AC-11: A dry-run retention lists exactly the rows that the real run then deletes.
#[test]
fn ac11_dry_run_retention_lists_exact_rows_deleted_by_real_run() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 10, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    for d in 0..6 {
        let ts = (t0 - Duration::days(d)).to_rfc3339();
        writeln!(tmp, "ts={ts} host=srv user=u action=ping seq={d}").unwrap();
    }
    tmp.flush().unwrap();

    svc.ingest_file(
        "test",
        tmp.path(),
        Some("ret-src"),
        Some(ParserKind::KeyValue),
        false,
    )
    .unwrap();
    svc.set_retention_policy(
        "test",
        &RetentionPolicy {
            id: 0,
            source_group: "default".to_string(),
            max_age_days: Some(2),
            max_events: Some(2),
            max_bytes: None,
            schedule_minutes: 60,
            enabled: true,
        },
    )
    .unwrap();

    let dry = svc.run_retention("test", true).unwrap();
    assert_eq!(dry.event_ids.len(), 4);
    assert_eq!(dry.deleted_count, 0);

    let real = svc.run_retention("test", false).unwrap();
    assert_eq!(real.event_ids, dry.event_ids);
    assert_eq!(real.deleted_count, 4);
    assert_eq!(svc.overview().unwrap().total_events, 2);
}

// AC-12: A change made in the GUI service calls is visible through the CLI and the TUI within two seconds.
#[test]
fn ac12_gui_service_mutation_is_visible_in_cli_and_tui_under_two_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("shared_wal.db");

    let start = Instant::now();
    let gui_service = LogforgeService::open(&db_path).unwrap();
    #[cfg(feature = "gui")]
    {
        let mut gui = logforge_gui::GuiApp::new(gui_service.clone(), 1280).unwrap();
        gui.select_screen("cases");
    }
    let created = gui_service
        .create_case(
            "gui",
            "Cross-Frontend Incident Verification",
            Severity::Critical,
            Some("analyst-1"),
            &[],
        )
        .unwrap();

    // Observe through CLI execution against the same SQLite WAL database
    let cli = Cli::parse_from([
        "logforge",
        "--db",
        db_path.to_str().unwrap(),
        "--format",
        "json",
        "case",
        "show",
        &created.id.to_string(),
    ]);
    let mut cli_out = Vec::new();
    execute_cli(cli, &mut cli_out).unwrap();
    let cli_text = String::from_utf8(cli_out).unwrap();
    assert!(cli_text.contains("Cross-Frontend Incident Verification"));

    // Observe through TUI screen rendering against a separate service handle on the same database
    let tui_service = LogforgeService::open(&db_path).unwrap();
    let mut tui = TuiApp::new(tui_service, true).unwrap();
    tui.selected_nav = NAV_ITEMS.iter().position(|n| n.id == "cases").unwrap();
    let frame = tui.render_lines(120, 30).join("\n");
    assert!(frame.contains("Cross-Frontend Incident Verification"));

    assert!(
        start.elapsed() < std::time::Duration::from_secs(2),
        "propagation took {:?}",
        start.elapsed()
    );
}

// Section 3 & 10: Capability matrix test across CLI, TUI, and GUI + case export strict DB fidelity.
#[test]
fn capability_matrix_and_case_export_integrity_across_cli_tui_and_gui() {
    let required_screens = [
        "overview",
        "search",
        "saved_queries",
        "sources",
        "schema",
        "detections",
        "alerts",
        "cases",
        "dashboards",
        "retention",
        "notifications",
        "audit",
        "settings",
        "about",
    ];
    for cap in required_screens {
        assert!(CLI_CAPABILITIES.contains(&cap), "CLI missing {cap}");
        assert!(TUI_CAPABILITIES.contains(&cap), "TUI missing {cap}");
        #[cfg(feature = "gui")]
        assert!(
            logforge_gui::GUI_CAPABILITIES.contains(&cap),
            "GUI missing {cap}"
        );
    }

    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    svc.load_demo_data("test").unwrap();

    // Render every screen in TUI and GUI to prove real data wiring without panics
    let mut tui = TuiApp::new(svc.clone(), false).unwrap();
    for idx in 0..NAV_ITEMS.len() {
        tui.selected_nav = idx;
        let lines = tui.render_lines(120, 32);
        assert!(!lines.is_empty());
    }

    #[cfg(feature = "gui")]
    {
        let mut gui = logforge_gui::GuiApp::new(svc.clone(), 1280).unwrap();
        let mut canvas = logforge_ui::Canvas::new(1280, 800, gui.theme.base);
        for item in NAV_ITEMS {
            gui.select_screen(item.id);
            gui.render_frame(&mut canvas, 16.0);
        }
    }

    // Verify all 4 case export formats contain every timeline entry
    let cases = svc.list_cases().unwrap();
    assert!(!cases.is_empty());
    let case = &cases[0];
    for fmt in [
        ExportFormat::Markdown,
        ExportFormat::Html,
        ExportFormat::Json,
        ExportFormat::Csv,
    ] {
        let report = svc.export_case(case.id, fmt).unwrap();
        for entry in &case.timeline {
            assert!(
                report.contains(&entry.kind),
                "format {fmt:?} missing timeline kind {}",
                entry.kind
            );
        }
    }
}
