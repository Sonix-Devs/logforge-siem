# Performance

Benchmarks live in `benches/pipeline_bench.rs` and run via `make bench` (`./scripts/bench.sh`).

## Targets and measurement status

Per Ground Rule 5 ("Do not write a number you did not measure"), no synthetic or estimated numbers are recorded prior to executing the benchmark binary on a Rust toolchain:

| Benchmark | Target workload | Measured result | Environment |
|---|---|---|---|
| Batch ingest (`ingest_file`) | 1,000,000-line log file | Unmeasured in local workspace (no local `cargo`); reproduce with `cargo bench --package logforge-cli --bench pipeline_bench` | Pending measurement |
| Search (`search_events`) | Parameterized + FTS5 search over 1,000,000 events | Unmeasured in local workspace; 100k ingest + dedup verified in CI via `ac01_ingest_100k_synthetic_file_twice_deduplicates_all` | CI runners |
| Rule evaluation (`evaluate_event`) | Per-event evaluation across starter rule pack | Unmeasured in local workspace; reproduce with `make bench` | Pending measurement |
