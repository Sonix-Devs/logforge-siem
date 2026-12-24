# Performance

The repository includes benchmarks and a script that fails a run when speed or memory gets worse. The numbers below are the stored baselines. The file does not say which machine or commit produced them, so compare against your own runs.

## Stored numbers and limits

| Measure | Baseline | Limit |
|---|---|---|
| Search, median over 1 million events | 11.9 ms | 50 ms |
| Search, slowest of 20 runs | 13.24 ms | 150 ms |
| Look up one event by ID | 0.01 ms | 1 ms |
| Terminal UI first screen | 1090.55 ms | 2500 ms |
| Desktop first frame, drawn off screen | 101.61 ms | 200 ms |
| Command line peak memory | 5.95 MB | 25 MB |
| Terminal UI peak memory | 5.89 MB | 40 MB |

The search figures use one narrow query that returns up to 50 rows. A broad search that matches many events is timed but has no limit. Memory is measured on a demo database of a few hundred events, so do not read it as the cost of a large one. Very short commands can even measure as zero. Desktop memory has a limit of 120 MB but nothing measures it.

## Running the benchmarks

For a quick run of parsing, rule checks and a search over 10,000 events:

```bash
make bench
```

This does not compare anything with the baselines.

For the full run with 1 million events, followed by the memory check and comparison:

```bash
cargo build --release --package logforge-cli --bin logforge
LOGFORGE_BENCH_1M=1 cargo bench --package logforge-cli --bench pipeline_bench 2>&1 | tee bench.log
bash scripts/measure-rss.sh target/release/logforge | tee -a bench.log
python3 scripts/check-bench-budget.py bench.log benchmarks/budget.json
```

The memory script needs Linux. These measurements run on your machine, not in CI.

## How a run passes or fails

A measure fails if it goes over its limit, or if it is more than 20 percent worse than the baseline plus a small allowance for noise. Anything that was not measured is listed but does not fail the run.

Adding `--record` to the last command writes better results into `benchmarks/budget.json`, even when the run fails. Check the change before you keep it.

## What affects speed in daily use

Ingest reads a whole file into memory, then parses and stores it in one go. Split very large files if memory is tight. While that runs, other actions in the same window have to wait.

Searches with a leading wildcard, such as `*failed`, have to scan more rows. Narrowing by time with `--from` and `--to` helps.

Old events stay until you run `retention run`, and the file does not shrink until you run `storage vacuum`.

The desktop window is drawn on the CPU, so a large window costs more than a small one.
