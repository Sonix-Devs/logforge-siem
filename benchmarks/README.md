# Benchmarks

`budget.json` stores the baseline numbers that your measurements are compared with. Run these on Linux from the repository root:

```bash
cargo build --release --package logforge-cli --bin logforge
LOGFORGE_BENCH_1M=1 cargo bench --package logforge-cli --bench pipeline_bench 2>&1 | tee bench.log
bash scripts/measure-rss.sh target/release/logforge | tee -a bench.log
python3 scripts/check-bench-budget.py bench.log benchmarks/budget.json
```

The last command fails if a number is over its budget or has become much worse than the baseline. The budgets are set in `scripts/check-bench-budget.py`. A metric that was not measured is listed and skipped.

To update the baseline, add `--record` to the last command and commit `budget.json`.
