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

#[test]
fn ac06_sequence_rule_fires_only_in_order_within_window() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();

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

#[test]
fn ac12_gui_service_mutation_is_visible_in_cli_and_tui_within_two_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("shared_wal.db");

    let gui_service = LogforgeService::open(&db_path).unwrap();
    #[cfg(feature = "gui")]
    {
        let mut gui = logforge_gui::GuiApp::new(gui_service.clone(), 1280).unwrap();
        gui.select_screen("cases");
    }
    let start = Instant::now();
    let created = gui_service
        .create_case(
            "gui",
            "Cross-Frontend Incident Verification",
            Severity::Critical,
            Some("analyst-1"),
            &[],
        )
        .unwrap();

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

    let tui_service = LogforgeService::open(&db_path).unwrap();
    let mut tui = TuiApp::new(tui_service, true).unwrap();
    tui.selected_nav = NAV_ITEMS.iter().position(|n| n.id == "cases").unwrap();
    let frame = tui.render_lines(120, 30).join("\n");
    assert!(frame.contains("Cross-Frontend Incident Verification"));

    assert!(
        start.elapsed() < std::time::Duration::from_secs(2),
        "the mutation did not reach the other front ends within two seconds: {:?}",
        start.elapsed()
    );
}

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
        gui.apply_pivot_filter("host:bastion01".to_string());
        assert_eq!(gui.search_input, "host:bastion01");
        assert!(gui.undo_last());
        assert_eq!(gui.search_input, "*");

        gui.select_screen("alerts");
        gui.begin_frame_regions();
        gui.render_frame(&mut canvas, 16.0);
        let bounds = gui.table.last_bounds();
        let first_row_y = bounds.y + logforge_ui::DataTableState::HEADER_H + 2;
        let row_h = logforge_ui::DataTableState::ROW_H;

        gui.press_at(bounds.x + 40, first_row_y + row_h * 2);
        assert_eq!(gui.table.selected_row, 2);
        assert!(gui.resize_drag.is_none());

        gui.press_at(bounds.x + 40, bounds.y + 10);
        assert_eq!(
            gui.table.selected_row, 2,
            "a header click moved the selection"
        );
        assert!(
            gui.resize_drag.is_none(),
            "a header middle started a resize"
        );

        let geometry = gui.table.column_geometry(bounds);
        let (column, rect) = (geometry[0].0, geometry[0].1);
        let before = gui.table.columns[column].width_px;
        let edge_x = rect.x + rect.w;
        gui.press_at(edge_x, bounds.y + 10);
        assert_eq!(gui.resize_drag, Some((column, edge_x)));
        gui.drag_to(edge_x + 24);
        assert_eq!(gui.table.columns[column].width_px, before + 24);
        gui.release_at();
        assert!(gui.resize_drag.is_none());

        gui.toggle_selection_at(bounds.x + 40, first_row_y);
        gui.toggle_selection_at(bounds.x + 40, first_row_y);
        assert!(gui.table.multi_selected.is_empty());

        gui.scroll_rows_at(bounds.x + 40, first_row_y, 3);
        assert_eq!(gui.table.scroll_row, 3);
        gui.scroll_rows_at(bounds.x + 40, first_row_y, -3);
        assert_eq!(gui.table.scroll_row, 0);

        gui.select_screen("search");
        gui.search_editing = false;
        assert_eq!(gui.copy_text(), None);
        gui.paste_text("ignored");
        assert!(gui.search_input != "ignored");

        gui.search_editing = true;
        gui.search_input = "host:srv04".to_string();
        assert_eq!(gui.copy_text().as_deref(), Some("host:srv04"));
        gui.paste_text(" AND severity:high\n\t");
        assert_eq!(gui.search_input, "host:srv04 AND severity:high ");
        gui.paste_text("\u{7}");
        assert_eq!(gui.search_input, "host:srv04 AND severity:high ");
        let cut = gui.cut_text();
        assert_eq!(cut.as_deref(), Some("host:srv04 AND severity:high "));
        assert!(gui.search_input.is_empty());
    }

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

#[test]
fn icon_colours_default_to_monochrome_and_persist_per_category() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("icons.db");
    let svc = LogforgeService::open(&db_path).unwrap();

    let cfg = svc.get_config().unwrap();
    assert_eq!(cfg.icons.mode, IconColorMode::Monochrome);
    assert!(cfg.icons.overrides.is_empty());
    assert_eq!(cfg.icons.color_for("alerts", "#FF6B6B"), None);

    let mut cfg = cfg;
    cfg.icons.mode = IconColorMode::Colourful;
    assert_eq!(
        cfg.icons.color_for("alerts", "#FF6B6B").as_deref(),
        Some("#FF6B6B")
    );

    cfg.icons.set("alerts", "#00d0ff");
    assert_eq!(
        cfg.icons.color_for("alerts", "#FF6B6B").as_deref(),
        Some("#00D0FF"),
        "a user colour is stored upper-case and wins over the default"
    );

    let saved = svc.update_config("test", cfg).unwrap();
    assert_eq!(saved.icons.mode, IconColorMode::Colourful);
    let reloaded = LogforgeService::open(&db_path)
        .unwrap()
        .get_config()
        .unwrap();
    assert_eq!(reloaded.icons.mode, IconColorMode::Colourful);
    assert_eq!(
        reloaded.icons.overrides.get("alerts").map(String::as_str),
        Some("#00D0FF")
    );

    let mut reloaded = reloaded;
    reloaded.icons.reset("alerts");
    assert_eq!(
        reloaded.icons.color_for("alerts", "#FF6B6B").as_deref(),
        Some("#FF6B6B")
    );
}

#[test]
fn a_config_written_before_icon_colours_existed_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("legacy.db");
    let svc = LogforgeService::open(&db_path).unwrap();
    let mut cfg = svc.get_config().unwrap();
    cfg.icons.mode = IconColorMode::Colourful;
    cfg.icons.set("cases", "#ABCDEF");
    svc.update_config("test", cfg).unwrap();

    let mut value = serde_json::to_value(svc.get_config().unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("icons");
    let parsed: AppConfig = serde_json::from_value(value).unwrap();
    assert_eq!(parsed.icons.mode, IconColorMode::Monochrome);
    assert!(parsed.icons.overrides.is_empty());

    let partial: IconColors =
        serde_json::from_value(serde_json::json!({ "overrides": { "cases": "#ABCDEF" } })).unwrap();
    assert_eq!(partial.mode, IconColorMode::Monochrome);
    assert_eq!(
        partial.overrides.get("cases").map(String::as_str),
        Some("#ABCDEF")
    );
}

#[test]
fn the_tui_and_the_gui_share_one_icon_colour_setting() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    let mut tui = TuiApp::new(svc.clone(), false).unwrap();

    assert_eq!(
        svc.get_config().unwrap().icons.mode,
        IconColorMode::Monochrome
    );
    tui.handle_key(
        logforge_tui::InputKey::Char('I'),
        logforge_tui::InputModifiers::SHIFT,
    );
    assert_eq!(
        svc.get_config().unwrap().icons.mode,
        IconColorMode::Colourful,
        "the TUI toggle must persist through the service"
    );
}

#[test]
fn icon_colours_are_validated_before_they_are_stored() {
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(
        Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap(),
    )))
    .unwrap();

    let mut cfg = svc.get_config().unwrap();
    cfg.icons.set("not_a_screen", "#FF6B6B");
    let err = svc.update_config("test", cfg.clone()).unwrap_err();
    assert!(
        format!("{err}").contains("not a navigation category"),
        "unexpected error: {err}"
    );

    let mut cfg = svc.get_config().unwrap();
    cfg.icons.set("alerts", "FF6B6");
    let err = svc.update_config("test", cfg).unwrap_err();
    assert!(
        format!("{err}").contains("RRGGBB"),
        "unexpected error: {err}"
    );

    let mut cfg = svc.get_config().unwrap();
    cfg.icons.set("alerts", "#FF6B6B");
    assert!(svc.update_config("test", cfg).is_ok());
}

#[cfg(feature = "gui")]
#[test]
fn the_gui_palette_filters_by_label_and_by_screen_id() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();

    gui.command_query.clear();
    assert_eq!(gui.command_matches().len(), NAV_ITEMS.len());

    gui.command_query = "case".to_string();
    assert_eq!(gui.command_matches(), vec!["cases"]);

    gui.command_query = "saved".to_string();
    assert_eq!(gui.command_matches(), vec!["saved_queries"]);

    gui.command_query = "zzzz".to_string();
    assert!(gui.command_matches().is_empty());

    gui.command_query = String::new();
    gui.command_selected = 0;
}

#[cfg(feature = "gui")]
#[test]
fn typing_into_the_search_box_edits_the_query_and_enter_commits_it() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();

    gui.search_input = "*".to_string();
    gui.type_char('x');
    assert_eq!(
        gui.search_input, "*",
        "typing outside edit mode must not edit"
    );

    gui.begin_search();
    assert!(gui.search_editing);
    assert_eq!(gui.active_screen(), "search");
    gui.search_input.clear();
    for c in "host:bastion01".chars() {
        gui.type_char(c);
    }
    assert_eq!(gui.search_input, "host:bastion01");

    gui.backspace();
    assert_eq!(gui.search_input, "host:bastion0");
    gui.backspace();
    assert_eq!(gui.search_input, "host:bastion");

    gui.commit_search();
    assert!(!gui.search_editing);
    assert!(gui.status_banner.contains("host:bastion"));

    gui.begin_search();
    gui.search_input = "   ".to_string();
    gui.commit_search();
    assert_eq!(
        gui.search_input, "*",
        "an empty query resets to the match-all star"
    );
}

#[cfg(feature = "gui")]
#[test]
fn shift_click_toggles_a_row_without_disturbing_the_single_selection() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    svc.load_demo_data("test").unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();
    let mut canvas = logforge_ui::Canvas::new(1280, 800, gui.theme.base);

    gui.select_screen("alerts");
    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 16.0);

    let bounds = gui.table.last_bounds();
    let row_h = logforge_ui::DataTableState::ROW_H;
    let first = bounds.y + logforge_ui::DataTableState::HEADER_H + 2;

    gui.press_at(bounds.x + 40, first + row_h);
    assert_eq!(gui.table.selected_row, 1);
    assert!(gui.table.multi_selected.is_empty());

    gui.toggle_selection_at(bounds.x + 40, first + row_h * 2);
    assert_eq!(gui.table.multi_selected.len(), 1);
    assert_eq!(
        gui.table.selected_row, 1,
        "shift-click moved the anchor row"
    );

    gui.toggle_selection_at(bounds.x + 40, first + row_h * 2);
    assert!(
        gui.table.multi_selected.is_empty(),
        "shift-click did not toggle off"
    );
}

#[cfg(feature = "gui")]
#[test]
fn a_missing_desktop_notifier_falls_back_to_an_in_window_toast() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();

    assert!(
        gui.toast.is_none(),
        "a toast appeared before one was asked for"
    );

    gui.apply_settings_action(logforge_gui::SettingsAction::PreviewBanner);

    let (text, _severity, frames) = gui.toast.as_ref().expect("no toast after the request");
    assert_eq!(frames, &240, "the toast did not get its full lifetime");
    let joined = format!("{}: {}", text[0], text[1]);
    assert!(
        !joined.contains('\u{1b}') && !joined.contains('\u{7}'),
        "the toast carried a control character: {joined:?}"
    );
    assert!(
        joined.contains("No notifications have been recorded yet"),
        "with no notifications the toast should say so, got {joined:?}"
    );
    assert!(
        gui.status_banner.contains("shown in the window")
            || gui.status_banner.contains("Desktop banner sent"),
        "the banner did not report which path it took: {}",
        gui.status_banner
    );

    let mut canvas = logforge_ui::Canvas::new(1280, 800, gui.theme.base);
    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 100.0);
    assert_eq!(
        gui.toast.as_ref().map(|t| t.2),
        Some(140),
        "the toast did not tick down"
    );

    gui.render_frame(&mut canvas, 139.0);
    assert_eq!(
        gui.toast.as_ref().map(|t| t.2),
        Some(1),
        "the toast did not nearly reach the end of its life"
    );

    gui.render_frame(&mut canvas, 139.0);
    assert!(gui.toast.is_none(), "the toast outlived its lifetime");
}

#[cfg(feature = "gui")]
#[test]
fn the_settings_filter_and_guide_search_take_typing_once_clicked() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();

    assert!(
        gui.edit_target.is_none(),
        "a field was focused before one was clicked"
    );
    gui.begin_edit(logforge_gui::EditTarget::SettingsFilter);
    assert_eq!(
        gui.edit_target,
        Some(logforge_gui::EditTarget::SettingsFilter)
    );
    assert!(
        !gui.search_editing,
        "focusing the settings filter also claimed the search box"
    );
    for c in "icon".chars() {
        gui.type_char(c);
    }
    assert_eq!(gui.settings_search, "icon");
    gui.backspace();
    assert_eq!(gui.settings_search, "ico");
    assert_eq!(gui.search_input, "*", "the settings filter wrote to search");

    gui.begin_edit(logforge_gui::EditTarget::AboutSearch);
    for c in "export".chars() {
        gui.type_char(c);
    }
    assert_eq!(gui.about_search, "export");
    assert_eq!(
        gui.settings_search, "ico",
        "the guide search wrote to the settings filter"
    );
    gui.end_edit();
    assert!(gui.edit_target.is_none());
    gui.type_char('z');
    assert_eq!(gui.about_search, "export", "typing still reached a field");
}

#[cfg(feature = "gui")]
#[test]
fn clicking_a_column_header_sorts_it_and_undo_puts_the_order_back() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    svc.load_demo_data("test").unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();
    let mut canvas = logforge_ui::Canvas::new(1280, 800, gui.theme.base);

    gui.select_screen("alerts");
    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 16.0);

    let bounds = gui.table.last_bounds();
    let header_y = bounds.y + logforge_ui::DataTableState::HEADER_H / 2;
    let geometry = gui.table.column_geometry(bounds);
    let (third, rect) = geometry[2];

    let before = (gui.table.sort_column, gui.table.sort_ascending);
    gui.press_at(rect.x + rect.w / 2, header_y);
    assert_eq!(
        gui.table.sort_column, third,
        "the third header did not sort"
    );

    assert!(
        gui.table.sort_ascending,
        "a fresh column did not start ascending"
    );
    gui.press_at(rect.x + rect.w / 2, header_y);
    assert!(
        !gui.table.sort_ascending,
        "a second click on the same header did not flip the direction"
    );

    assert!(gui.undo_last(), "the sort was not on the undo stack");
    assert_eq!(
        (gui.table.sort_column, gui.table.sort_ascending),
        (third, true),
        "undo did not restore the previous order"
    );

    assert!(gui.undo_last());
    assert_eq!(
        (gui.table.sort_column, gui.table.sort_ascending),
        before,
        "undo did not walk back to where the clicking started"
    );

    gui.press_at(rect.x + rect.w - 2, header_y);
    assert_eq!(
        (gui.table.sort_column, gui.table.sort_ascending),
        before,
        "a click on the resize edge also sorted the column"
    );
}

#[cfg(feature = "gui")]
#[test]
fn a_row_copies_with_tabs_and_the_visible_view_exports_as_csv_and_json() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    svc.load_demo_data("test").unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();
    let mut canvas = logforge_ui::Canvas::new(1280, 800, gui.theme.base);

    gui.select_screen("alerts");
    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 16.0);

    let row = gui.copy_rows().expect("no row to copy");
    assert!(
        row.contains('\t'),
        "the copied row was not tab separated: {row:?}"
    );
    assert!(!row.contains('\n'), "one row copied as several lines");

    gui.begin_search();
    assert!(
        gui.copy_rows().is_none(),
        "copy grabbed a table row while a text field had focus"
    );
    gui.end_edit();
    gui.select_screen("alerts");
    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 16.0);

    let csv_path = gui
        .export_view(logforge_gui::TableExport::Csv)
        .expect("csv export failed");
    let csv = std::fs::read_to_string(&csv_path).unwrap();
    assert!(csv.ends_with('\n'), "the csv did not end with a newline");
    let visible = gui.table.visible_columns().len();
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv.as_bytes());
    assert_eq!(
        reader.headers().unwrap().len(),
        visible,
        "the header did not carry every visible column"
    );
    let rows: Vec<_> = reader
        .records()
        .collect::<std::result::Result<_, _>>()
        .unwrap();
    assert_eq!(
        rows.len(),
        gui.table.rows.borrow().len(),
        "the csv did not carry every captured row"
    );
    assert!(!rows.is_empty(), "the alerts screen exported no rows");
    for row in &rows {
        assert_eq!(
            row.len(),
            visible,
            "a row parsed with the wrong column count: {row:?}"
        );
    }
    let first = &rows[0];
    assert!(
        !first.iter().any(|cell| cell.contains('\n')),
        "a newline survived inside a parsed cell"
    );

    let json_path = gui
        .export_view(logforge_gui::TableExport::Json)
        .expect("json export failed");
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(json.starts_with('[') && json.ends_with(']'), "{json}");
    assert!(json.contains("\":\""), "the json has no key and value pair");

    let _ = std::fs::remove_file(csv_path);
    let _ = std::fs::remove_file(json_path);
}

#[cfg(feature = "gui")]
#[test]
fn the_column_chooser_hides_a_column_from_the_table_and_from_an_export() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    svc.load_demo_data("test").unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();
    let mut canvas = logforge_ui::Canvas::new(1280, 800, gui.theme.base);

    gui.select_screen("alerts");
    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 16.0);

    let entries = gui.column_chooser_entries();
    assert!(entries.len() >= 2, "the chooser listed no columns");
    assert!(entries.iter().all(|(_, _, shown)| *shown));

    let (idx, title, _) = entries[1].clone();
    gui.toggle_column(idx);
    assert!(!gui.column_chooser_entries()[1].2, "{title} did not hide");
    assert!(
        gui.status_banner.contains("hidden"),
        "{}",
        gui.status_banner
    );

    gui.begin_frame_regions();
    gui.render_frame(&mut canvas, 16.0);
    let path = gui
        .export_view(logforge_gui::TableExport::Csv)
        .expect("csv export failed");
    let csv = std::fs::read_to_string(&path).unwrap();
    assert!(
        !csv.lines().next().unwrap().contains(&title),
        "a hidden column reached the export header: {:?}",
        csv.lines().next()
    );
    let _ = std::fs::remove_file(path);

    let all: Vec<usize> = gui.column_chooser_entries().iter().map(|e| e.0).collect();
    for i in all {
        if gui.column_chooser_entries()[i].2 {
            gui.toggle_column(i);
        }
    }
    let still = gui.column_chooser_entries().iter().filter(|e| e.2).count();
    assert_eq!(still, 1, "every column was hidden, leaving nothing to draw");
}

#[cfg(feature = "gui")]
#[test]
fn a_column_moves_left_and_right_and_undo_puts_it_back() {
    let t0 = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(t0))).unwrap();
    let mut gui = logforge_gui::GuiApp::new(svc, 1280).unwrap();

    let titles: Vec<String> = gui.table.columns.iter().map(|c| c.title.clone()).collect();
    assert!(titles.len() >= 3, "not enough columns to move");

    assert!(gui.move_column(1, -1), "moving left was refused");
    assert_eq!(gui.table.columns[0].title, titles[1]);
    assert_eq!(gui.table.columns[1].title, titles[0]);

    assert!(gui.undo_last(), "the move was not on the undo stack");
    assert_eq!(
        gui.table
            .columns
            .iter()
            .map(|c| c.title.clone())
            .collect::<Vec<_>>(),
        titles,
        "undo did not restore the column order"
    );

    assert!(gui.move_column(0, 1));
    assert_eq!(
        gui.table.columns[1].title, titles[0],
        "moving right did not land"
    );

    let before = gui
        .table
        .columns
        .iter()
        .map(|c| c.title.clone())
        .collect::<Vec<_>>();
    assert!(
        !gui.move_column(0, -1),
        "the first column moved past the left edge"
    );
    let last = gui.table.columns.len() - 1;
    assert!(
        !gui.move_column(last, 1),
        "the last column moved past the right edge"
    );
    assert_eq!(
        gui.table
            .columns
            .iter()
            .map(|c| c.title.clone())
            .collect::<Vec<_>>(),
        before,
        "a refused move still reordered the columns"
    );
}
