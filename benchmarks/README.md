# Benchmarks

`benchmarks/budget.json` holds the best value seen for each measured metric on
the CI machine, in milliseconds or megabytes. The `bench` job measures the
budgets on one million events and fails when a metric exceeds its budget in
`scripts/check-bench-budget.py` or regresses by more than 20 percent against
this file.

To record a better run after a real improvement:

```bash
LOGFORGE_BENCH_1M=1 cargo bench --package logforge-cli --bench pipeline_bench 2>&1 | tee bench.log
python3 scripts/check-bench-budget.py bench.log benchmarks/budget.json --record
```

The file only ever moves downwards: `--record` keeps the smaller of the new
value and the stored one, so a slow day cannot loosen the gate.
