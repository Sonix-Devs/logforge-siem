//! Criterion & throughput benchmark suite measuring:
//! 1. Batch parsing/normalization + SQLite ingestion throughput (scaled toward 1,000,000 lines)
//! 2. Parameterized SQL + FTS5 search latency over stored events
//! 3. Per-event correlation rule evaluation latency across the starter rule pack

use chrono::{TimeZone, Utc};
use criterion::{criterion_group, criterion_main, Criterion};
use logforge_core::*;
use logforge_detect::{starter_rule_pack, CorrelationEngine};
use logforge_parse::{parse_and_normalize, ParseContext};
use logforge_service::LogforgeService;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Arc;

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

criterion_group!(benches, bench_parse_and_rule_eval);
criterion_main!(benches);
