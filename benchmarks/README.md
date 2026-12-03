# Benchmarks

Two terminal numbers are kept apart on purpose. `tui_startup_ms` covers what
happens before the screen can exist: opening a quarter of a gigabyte of
database and reading the first overview out of it, which is dominated by the
cold page cache on a fresh runner. `tui_first_frame_ms` covers drawing the
next frame from an application that is already running, and that is the number
a person feels while the screen is live.

`benchmarks/budget.json` holds the best value seen for each measured metric on
the CI machine, in milliseconds or megabytes. The `bench` job measures the
budgets on one million events and fails when a metric exceeds its budget in
`scripts/check-bench-budget.py` or regresses by more than 20 percent against
this file.

The gallery first frame got slower on purpose when the interface moved from
flat fills to glass: a frame now blurs a patch of the screen behind every
translucent panel, refracts its rim, and composites a blurred mask for its
shadow, where before it painted three solid rectangles. That is the trade the
look is buying, and the stored baseline carries the cost so the gate stays
honest about everything else.

The gallery first frame is the noisiest number here: the same code measured
sixty three, eighty eight, one hundred and four and one hundred and seventeen
milliseconds on four consecutive runs, because it draws a whole window through
the glass path on a shared runner. It gets a wider floor than the others, and so do the
ninety ninth percentile of search and the cold startup, so the gate reports a
change in kind rather than a change in luck.

The twenty percent regression rule ignores a flat one millisecond, because
several of these metrics are small enough that a single tick of the clock on a
shared runner reads as a large percentage. The gate is there to catch a doubled
query or a leaked buffer, not the last hundredth of a millisecond.

When a change makes a number honestly bigger, such as the overview screen
gaining a chart and a heat strip that it now has to draw, the stored baseline is
updated with the new measurement and the reason belongs in the same commit.

To record a better run after a real improvement:

```bash
LOGFORGE_BENCH_1M=1 cargo bench --package logforge-cli --bench pipeline_bench 2>&1 | tee bench.log
python3 scripts/check-bench-budget.py bench.log benchmarks/budget.json --record
```

The file only ever moves downwards: `--record` keeps the smaller of the new
value and the stored one, so a slow day cannot loosen the gate.
