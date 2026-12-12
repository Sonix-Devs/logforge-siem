#!/usr/bin/env python3
import json
import re
import sys
from pathlib import Path

BUDGETS = {
    "search_median_ms": 50.0,
    "search_p99_ms": 150.0,
    "point_lookup_ms": 1.0,
    "cli_first_output_ms": 20.0,
    "tui_startup_ms": 2500.0,
    "tui_first_frame_ms": 60.0,
    "gui_first_frame_ms": 200.0,
    "rss_cli_mb": 25.0,
    "rss_tui_mb": 40.0,
    "rss_gui_mb": 120.0,
}

REGRESSION_FRACTION = 0.20

HIGHER_IS_BETTER = {"throughput_1m_lps"}

NOISE_FLOOR_MS = 1.0
NOISY_KEYS = {
    "gui_first_frame_ms": 25.0,
    "search_p99_ms": 10.0,
    "tui_startup_ms": 400.0,
    "rss_cli_mb": 4.0,
    "rss_tui_mb": 4.0,
    "rss_gui_mb": 8.0,
}

PATTERNS = {
    "search_median_ms": re.compile(r"MEASURED_SEARCH_MEDIAN_MS:\s*([0-9.]+)"),
    "search_p99_ms": re.compile(r"MEASURED_SEARCH_P99_MS:\s*([0-9.]+)"),
    "search_broad_ms": re.compile(r"MEASURED_SEARCH_BROAD_MS:\s*([0-9.]+)"),
    "events_1m": re.compile(r"MEASURED_1M_EVENTS:\s*([0-9.]+)"),
    "ingest_1m_s": re.compile(r"MEASURED_1M_INGEST_S:\s*([0-9.]+)"),
    "throughput_1m_lps": re.compile(r"MEASURED_1M_THROUGHPUT_LPS:\s*([0-9.]+)"),
    "point_lookup_ms": re.compile(r"MEASURED_POINT_LOOKUP_MS:\s*([0-9.]+)"),
    "cli_first_output_ms": re.compile(r"MEASURED_CLI_FIRST_OUTPUT_MS:\s*([0-9.]+)"),
    "tui_startup_ms": re.compile(r"MEASURED_TUI_STARTUP_MS:\s*([0-9.]+)"),
    "tui_first_frame_ms": re.compile(r"MEASURED_TUI_FIRST_FRAME_MS:\s*([0-9.]+)"),
    "gui_first_frame_ms": re.compile(r"MEASURED_GUI_FIRST_FRAME_MS:\s*([0-9.]+)"),
    "rss_cli_mb": re.compile(r"MEASURED_RSS_CLI_MB:\s*([0-9.]+)"),
    "rss_tui_mb": re.compile(r"MEASURED_RSS_TUI_MB:\s*([0-9.]+)"),
    "rss_gui_mb": re.compile(r"MEASURED_RSS_GUI_MB:\s*([0-9.]+)"),
}


def parse_measurements(text: str) -> dict[str, float]:
    found: dict[str, float] = {}
    for key, pattern in PATTERNS.items():
        match = pattern.search(text)
        if match:
            found[key] = float(match.group(1))
    return found


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: check-bench-budget.py MEASURED_LOG BASELINE_JSON [--record]")
        return 2
    log_path = Path(sys.argv[1])
    baseline_path = Path(sys.argv[2])
    record = "--record" in sys.argv[3:]

    measured = parse_measurements(log_path.read_text())
    if not measured:
        print("no MEASURED_ lines found in the log")
        return 1

    baseline: dict[str, float] = {}
    if baseline_path.exists():
        baseline = json.loads(baseline_path.read_text())

    failures = 0
    rows = []
    for key in sorted(measured):
        value = measured[key]
        budget = BUDGETS.get(key)
        worst = baseline.get(key)
        over_budget = budget is not None and value > budget
        floor = NOISY_KEYS.get(key, NOISE_FLOOR_MS if key.endswith("_ms") else 0.0)
        if key in HIGHER_IS_BETTER:
            regressed = (
                worst is not None
                and value < worst * (1.0 - REGRESSION_FRACTION) - floor
            )
        else:
            regressed = (
                worst is not None
                and value > worst * (1.0 + REGRESSION_FRACTION) + floor
            )
        status = "ok"
        if over_budget:
            status = "over budget"
            failures += 1
        if regressed:
            status = f"regressed >20% vs {worst:.2f} plus {floor:g} noise floor"
            failures += 1
        rows.append((key, value, budget, worst, status))

    print(f"{'metric':26} {'measured':>10} {'budget':>10} {'baseline':>10}  status")
    for key, value, budget, worst, status in rows:
        budget_text = f"{budget:.2f}" if budget is not None else "-"
        worst_text = f"{worst:.2f}" if worst is not None else "-"
        print(f"{key:26} {value:10.2f} {budget_text:>10} {worst_text:>10}  {status}")

    missing = [key for key in BUDGETS if key not in measured]
    if missing:
        print(f"not measured in this run: {', '.join(sorted(missing))}")

    summary = "; ".join(f"{key}={measured[key]:.2f}" for key in sorted(measured))
    print(f"::notice title=measured::{summary}")

    if record:
        merged = dict(baseline)
        for key, value in measured.items():
            previous = merged.get(key)
            if previous is None:
                merged[key] = value
            elif key in HIGHER_IS_BETTER:
                merged[key] = max(previous, value)
            else:
                merged[key] = min(previous, value)
        baseline_path.write_text(json.dumps(merged, indent=2, sort_keys=True) + "\n")
        print(f"recorded {len(measured)} measurements into {baseline_path}")

    if failures:
        print(
            "::error title=bench budget::"
            + "; ".join(
                f"{key}={value:.2f} ({status})"
                for key, value, _budget, _worst, status in rows
                if status != "ok"
            )
        )
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
