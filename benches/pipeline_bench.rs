use chrono::{TimeZone, Utc};
use criterion::{criterion_group, criterion_main, Criterion};
use logforge_core::*;
use logforge_detect::{starter_rule_pack, CorrelationEngine};
use logforge_parse::{parse_and_normalize, ParseContext};
use logforge_service::LogforgeService;
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::time::Instant;

fn bench_parse_and_rule_eval(c: &mut Criterion) {
    let now = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let ctx = ParseContext::new(now);
    let line = "<38>1 2026-06-01T12:00:00Z bastion01 sshd 4412 - - Failed password for admin from 198.51.100.214 port 49100 ssh2";

    c.bench_function("parse_rfc5424_line", |b| {
        b.iter(|| {
            let _ = parse_and_normalize(ParserKind::Rfc5424, line, &ctx).unwrap();
        });
    });

    let mut rules = starter_rule_pack(now).rules;
    for (idx, r) in rules.iter_mut().enumerate() {
        r.id = (idx + 1) as i64;
    }
    let mut engine = CorrelationEngine::new();
    engine.load_rules(&rules, &BTreeMap::new()).unwrap();

    let ev = NormalizedEvent {
        id: 1,
        source_id: 1,
        event_ts: now,
        ingested_at: now,
        original_ts: now.to_rfc3339(),
        host: Some("bastion01".to_string()),
        user: Some("admin".to_string()),
        src_ip: Some("198.51.100.214".to_string()),
        dst_ip: None,
        src_port: Some(49100),
        dst_port: Some(22),
        action: Some("ssh_login".to_string()),
        outcome: Some("failure".to_string()),
        process: Some("sshd".to_string()),
        severity: Severity::Medium,
        message: "Failed password for admin".to_string(),
        fields: BTreeMap::new(),
        raw_line: line.to_string(),
        redacted: false,
        redacted_fields: Vec::new(),
        dedup_hash: "h1".to_string(),
        duplicate_count: 0,
        is_demo: false,
    };

    c.bench_function("rule_evaluation_per_event_8_rules", |b| {
        b.iter(|| {
            let _ = engine.evaluate_event(&ev);
        });
    });

    if std::env::var("LOGFORGE_BENCH_1M").as_deref() == Ok("1") {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("bench_1m.db");
        let log_path = dir.path().join("synthetic_1m.log");
        {
            let f = std::fs::File::create(&log_path).unwrap();
            let mut w = BufWriter::new(f);
            for i in 0..1_000_000_u64 {
                writeln!(
                    w,
                    "ts=2026-06-01T12:00:00Z host=srv{:02} user=u{} src_ip=10.0.{}.{} action=auth outcome=success msg=\"session ticket {}{}\"",
                    i % 32,
                    i % 128,
                    (i / 250) % 250,
                    i % 250,
                    i,
                    if i % 100 == 0 { " needle" } else { "" }
                )
                .unwrap();
            }
            w.flush().unwrap();
        }

        let svc =
            LogforgeService::open_with_clock(&db_path, Arc::new(FixedClock::new(now))).unwrap();
        let rules_to_disable = svc.list_rules().unwrap();
        for r in rules_to_disable {
            let _ = svc.set_rule_enabled("bench", r.id, false);
        }

        let t_ingest = Instant::now();
        let summary = svc
            .ingest_file(
                "bench",
                &log_path,
                Some("bench-1m"),
                Some(ParserKind::KeyValue),
                false,
            )
            .unwrap();
        let ingest_secs = t_ingest.elapsed().as_secs_f64();
        let ingest_lps = summary.inserted_events as f64 / ingest_secs;
        println!(
            "MEASURED_1M_INGEST: inserted={} elapsed_s={:.3} throughput_lps={:.0}",
            summary.inserted_events, ingest_secs, ingest_lps
        );

        measure_tui_first_frame(&db_path, now);
        measure_gui_first_frame();

        let mut search_ms = Vec::new();
        for _ in 0..20 {
            let t_s = Instant::now();
            let resp = svc
                .search("host:srv04 AND \"needle\"", None, None, None, 50, 0)
                .unwrap();
            assert!(resp.total_matches > 0);
            search_ms.push(t_s.elapsed().as_secs_f64() * 1000.0);
        }
        search_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median_search_ms = search_ms[search_ms.len() / 2];
        let p99_index = ((search_ms.len() as f64 * 0.99) as usize).min(search_ms.len() - 1);
        let p99_search_ms = search_ms[p99_index];
        println!("MEASURED_SEARCH_MEDIAN_MS: {median_search_ms:.2}");
        println!("MEASURED_SEARCH_P99_MS: {p99_search_ms:.2}");

        let mut broad_ms = Vec::new();
        for _ in 0..5 {
            let t_b = Instant::now();
            let resp = svc
                .search("host:srv04 AND \"ticket\"", None, None, None, 50, 0)
                .unwrap();
            assert!(resp.total_matches > 0);
            broad_ms.push(t_b.elapsed().as_secs_f64() * 1000.0);
        }
        broad_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "MEASURED_SEARCH_BROAD_MS: {:.2}",
            broad_ms[broad_ms.len() / 2]
        );

        let mut lookup_ms = Vec::new();
        for id in 1..=200_i64 {
            let t_l = Instant::now();
            let found = svc.event_by_id(id).unwrap();
            lookup_ms.push(t_l.elapsed().as_secs_f64() * 1000.0);
            assert!(found.is_some());
        }
        lookup_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "MEASURED_POINT_LOOKUP_MS: {:.4}",
            lookup_ms[lookup_ms.len() / 2]
        );

        println!(
            "MEASURED_1M_INGEST: inserted={} elapsed_s={:.3} throughput_lps={:.0}",
            summary.inserted_events, ingest_secs, ingest_lps
        );

        measure_tui_first_frame(&db_path, now);
        measure_gui_first_frame();
        return;
    }

    let svc = LogforgeService::in_memory_with_clock(Arc::new(FixedClock::new(now))).unwrap();
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    for i in 0..10_000 {
        writeln!(
            tmp,
            "ts=2026-06-01T12:00:00Z host=srv{:02} user=u{} src_ip=10.0.1.{} action=auth outcome=success seq={i}",
            i % 16,
            i % 32,
            i % 250
        )
        .unwrap();
    }
    tmp.flush().unwrap();
    svc.ingest_file(
        "bench",
        tmp.path(),
        Some("bench-src"),
        Some(ParserKind::KeyValue),
        false,
    )
    .unwrap();

    c.bench_function("search_indexed_and_fts5_10k", |b| {
        b.iter(|| {
            let _ = svc
                .search("host:srv04 AND \"auth\"", None, None, None, 50, 0)
                .unwrap();
        });
    });
}

fn measure_tui_first_frame(db_path: &std::path::Path, now: chrono::DateTime<chrono::Utc>) {
    let mut cold = Vec::new();
    let mut warm = Vec::new();
    for _ in 0..5 {
        let svc = match LogforgeService::open_with_clock(db_path, Arc::new(FixedClock::new(now))) {
            Ok(svc) => svc,
            Err(_) => return,
        };
        let started = Instant::now();
        let app = match logforge_tui::TuiApp::new(svc, false) {
            Ok(app) => app,
            Err(_) => return,
        };
        let _ = app.render_lines(120, 40);
        cold.push(started.elapsed().as_secs_f64() * 1000.0);
        let started = Instant::now();
        let _ = app.render_lines(120, 40);
        warm.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    cold.sort_by(|a, b| a.partial_cmp(b).unwrap());
    warm.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "MEASURED_TUI_STARTUP_MS: {:.2}",
        cold[cold.len() / 2]
    );
    println!(
        "MEASURED_TUI_FIRST_FRAME_MS: {:.2}",
        warm[warm.len() / 2]
    );
}

fn measure_gui_first_frame() {
    use logforge_ui::gallery::{render_shot, Breakpoint, LookVariant, ScreenId};
    let mut samples = Vec::new();
    for _ in 0..5 {
        let started = Instant::now();
        let shot = render_shot(
            ScreenId::Overview,
            Breakpoint::Expanded,
            LookVariant::ALL[1],
        );
        let _ = shot.png.len();
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "MEASURED_GUI_FIRST_FRAME_MS: {:.2}",
        samples[samples.len() / 2]
    );
}

criterion_group!(benches, bench_parse_and_rule_eval);
criterion_main!(benches);
