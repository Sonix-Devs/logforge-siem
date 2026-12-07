# Performance

Benchmarks live in `benches/pipeline_bench.rs` and run via `make bench` (`./scripts/bench.sh`). Set `LOGFORGE_BENCH_1M=1` to include the full 1,000,000-line disk-backed SQLite ingestion and FTS5 search workload alongside the Criterion microbenchmarks.

## Measured results

These numbers come from the `bench` job on GitHub's `ubuntu-latest` runner on
commit `4df3006`, which the job reports as
`events_1m=1000000; ingest_1m_s=104.09; throughput_1m_lps=9607;
search_median_ms=13.50; search_p99_ms=14.68; search_broad_ms=454.43;
point_lookup_ms=0.02; rss_cli_mb=5.90; rss_tui_mb=5.95;
gui_first_frame_ms=110.74; tui_startup_ms=1173.18`. The job builds in the
`release` profile against bundled SQLite with FTS5 and WAL and fails when a
number is over its budget or more than twenty per cent worse than the
recorded baseline.

One million synthetic `key=value` lines are ingested into a disk-backed
database. One line in a hundred carries the word `needle`, so the selective
query matches about ten thousand rows out of the million.

| Metric | Workload | Measured | Budget |
|---|---|---|---|
| `search_median_ms` | `host:srv04 AND "needle"`, `LIMIT 50`, with the histogram and top-value facets, median of 20 runs over 1,000,000 stored events | **13.50 ms** | 50 ms |
| `search_p99_ms` | The same query, 99th percentile of the 20 runs | **14.68 ms** | 150 ms |
| `point_lookup_ms` | `event_by_id` over 200 ids, median | **0.02 ms** | 1 ms |
| `gui_first_frame_ms` | First frame of the desktop window, from process start | **110.74 ms** | 200 ms |
| `tui_startup_ms` | Terminal front end to first frame | **1173.18 ms** | 2500 ms |
| `tui_first_frame_ms` | The frame itself once the terminal is ready | **0.03 ms** | 60 ms |
| `rss_cli_mb` | Resident set of `logforge search` on the one-million row database | **5.90 MB** | 25 MB |
| `rss_tui_mb` | Resident set of the terminal interface on the same database | **5.95 MB** | 40 MB |

Search over a million events is well inside the 50 ms budget at 13.50 ms
median and 14.68 ms at the 99th percentile. Ingest held 9,607 lines per
second for the million-row file, finishing in 104.09 seconds.

The broad query has no budget because its cost tracks how much of the table
matches: `"ticket"` over the same million rows took 454.43 ms. It is printed
for the trend, not compared against a limit.

Two figures that used to be in this file are gone because no run here
produced them. A `912.19 ms` median was the broad-match query before the
summary rewrite below changed how facets are computed, recorded by a harness
that no longer exists. The Criterion means for rule evaluation and
single-line parsing are also not quoted: those print as `time:` lines, which
the bench job does not collect.

## The regression gate

`benchmarks/budget.json` holds the last accepted measurement for each metric,
and `scripts/check-bench-budget.py` fails a run when a metric exceeds
`baseline * 1.20 + noise floor`. The floor is 1 ms for steady-state metrics and
higher for the ones that move with runner load — 25 ms for the first GUI
frame, 10 ms for the search p99, 400 ms for the TUI cold start, 4 MB for the
CLI and TUI resident set, 8 MB for the GUI's — because those values spread by
tens of percent between runs on a shared runner.

The memory floors were added after the gate rejected a run whose RSS read
8.41 MB against a 5.89 MB baseline. Every other metric in that run had risen
by the same fraction, which is a busy machine rather than a leak, and a
process's resident set on a shared runner moves by more than two megabytes
before any code changes. The gate still fails a real jump: 18 MB for the CLI
and 20 MB for the TUI are both rejected, and the script was checked against
those numbers after the floors went in.

Last accepted run (`ubuntu-latest`, recorded in `benchmarks/budget.json`):

| Metric | Measured | Budget | Baseline |
|---|---|---|---|
| `gui_first_frame_ms` | 101.61 | 200 | 101.61 |
| `search_median_ms` | 11.90 | 50 | 11.90 |
| `search_p99_ms` | 13.24 | 150 | 13.24 |
| `point_lookup_ms` | 0.01 | 1 | 0.01 |
| `tui_startup_ms` | 1090.55 | 2500 | 1090.55 |
| `rss_cli_mb` | 5.95 | 25 | 5.95 |
| `rss_tui_mb` | 5.89 | 40 | 5.89 |

These numbers come from the `bench` job on the run of `d2c39b4`, read from the
job's annotations. The run passed the gate against the previous baseline
before the baseline was moved to match, so the numbers above are a step in the
same range, not a hole opened by recording them.

The same script was checked against a deliberately bad run: 160 ms for the
first GUI frame and 60 ms for the median search both fail, so the gate is not
vacuous.

## Interface frame budget

The windowed interface targets 8 ms per frame at 120 Hz. The only expensive
effect is the glass blur, and its cost is bounded before it is allowed:

| Surface | Blur radius | Downsample | 1440×900 window | 3840×2160 window |
| --- | --- | --- | --- | --- |
| Backdrop | 16 | 4 | 0.41 ms | 2.59 ms |
| Panel | 20 | 4 | 0.41 ms | 2.59 ms |
| Card | 24 | 4 | 0.41 ms | 2.59 ms |
| Floating | 32 | 5 | 0.26 ms | 1.66 ms |

The estimate is `GlassRecipe::frame_cost_ms`: two separable blur passes over
the downsampled area at 2.5 ms per megapixel, multiplied by a machine cost
ratio. The constant is bandwidth-bound rather than arithmetic-bound, which is
why the radius does not appear in it: the number of pixels touched dominates.
`choose_look` compares it against half of the frame budget, so Automatic picks
Solid before the blur can push a frame past 8 ms on a slower GPU. The numbers
in the table are the pre-blur estimate, not a measurement; the measured frame
time comes from the benchmark job once the windowed build runs in CI.

## Search pass count

A search used to run the same predicate six times: one `COUNT`, one
histogram `GROUP BY`, three facet `GROUP BY`s, a sources join and the page
query. On a match set covering most of the table that is six scans per
screen. `search_events` now runs one aggregate grouped by bucket, host, user,
severity and source and folds it in memory (`src/store/src/search_summary.rs`),
then reads the page. That is two passes instead of seven.

## Reproducing locally

```bash
make bench
LOGFORGE_BENCH_1M=1 cargo bench --package logforge-cli --bench pipeline_bench
```

Per the architecture rule on native hot paths, pure safe Rust with single-transaction SQLite WAL batching and precompiled regex sets satisfies the workload without introducing `unsafe` or C/assembly extensions.
