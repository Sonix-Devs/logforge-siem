# Quality and Verification Matrix

Current project status: **In progress — core engine, CLI, TUI, headless UI/GUI frame rendering, 1M-line benchmarks, and cross-platform CI verified on Ubuntu, macOS, and Windows; interactive desktop compositor window inspection and maintainer visual assets remain pending.**

## Acceptance criteria (Section 4)

| # | Acceptance criterion | Automated test name (`src/cli/tests/acceptance.rs`) | Status |
|---|---|---|---|
| 1 | Ingesting a 100,000-line synthetic file twice stores each event once and reports the duplicate count | `ac01_ingest_100k_synthetic_file_twice_deduplicates_all` | Passed on Linux, macOS, Windows |
| 2 | A malformed line is stored in `malformed_events` with a reason and never stops ingestion | `ac02_malformed_line_stored_with_reason_without_stopping_ingestion` | Passed on Linux, macOS, Windows |
| 3 | The same instant written in three timezone formats normalizes to one UTC value | `ac03_three_timezone_formats_normalize_to_single_utc_instant` | Passed on Linux, macOS, Windows |
| 4 | A redacted field is marked redacted in search results and the original value is not in the database | `ac04_redacted_secret_is_marked_and_absent_everywhere_in_database_and_exports` | Passed on Linux, macOS, Windows |
| 5 | A threshold rule fires exactly once for a burst and again only after the window passes | `ac05_threshold_rule_fires_once_for_burst_and_again_after_window` | Passed on Linux, macOS, Windows |
| 6 | A sequence rule fires only when the steps occur in order within the window | `ac06_sequence_rule_fires_only_in_order_within_window` | Passed on Linux, macOS, Windows |
| 7 | With the queue full and the drop policy on, the drop counter equals the number of lines lost | `ac07_full_queue_with_drop_policy_records_exact_lost_lines` | Passed on Linux, macOS, Windows |
| 8 | `audit verify` fails after one audit row is edited by hand | `ac08_audit_verify_fails_after_manual_row_tampering` | Passed on Linux, macOS, Windows |
| 9 | A restart in the middle of a correlation window does not lose the window | `ac09_restart_mid_correlation_window_preserves_window` | Passed on Linux, macOS, Windows |
| 10 | A search query with SQL metacharacters returns results or a parse error and never alters the database | `ac10_search_with_sql_metacharacters_never_alters_database` | Passed on Linux, macOS, Windows |
| 11 | A dry-run retention lists exactly the rows that the real run then deletes | `ac11_dry_run_retention_lists_exact_rows_deleted_by_real_run` | Passed on Linux, macOS, Windows |
| 12 | A change made in the GUI service calls is visible through the CLI and the TUI within two seconds | `ac12_gui_service_mutation_is_visible_in_cli_and_tui_under_two_seconds` | Passed on Linux, macOS, Windows |

## Audit against Sections 2 and 6.4 (honest status & remaining gaps)

| Scope area | Implemented & verified in CI | Remaining gap / honest status |
|---|---|---|
| Ingestion, parsing, processing, search, detection, alerts, cases, retention, audit, notifications, demo data (Section 2) | All 7 parsers + fuzz targets, auto-detect, UTC/DST/missing-year timestamps, pre-storage redaction (tokens, secrets, PEM keys, Luhn cards), dedup hashing, local enrichment + CSV import, parameterized query language + FTS5 + CIDR, 6 stateful rule kinds with persisted windows, starter rule pack, case timelines + 4 export formats, retention dry/real runs, online backup/restore, SHA-256 `audit_log`, per-user `notifier` autostart, seeded `demo load`/`clear`. | Verified across Linux, macOS, and Windows test suites. Live OS notification popups (`notify-send` / macOS / Windows desktop session) require an interactive desktop session. |
| Design system, themes, charts, and navigation rail (`src/ui`, Sections 6.1–6.4, 7) | Custom `Canvas`, buttons, inputs, switches, checkboxes, selects, severity chips, toasts, command palette, `DataTableState` (sticky header, sort, resize, reorder, pin, data bars, category markers, multi-select, virtual scroll), 6 chart types (line, bar, stacked bar, heatmap, sorted horizontal bar, ring), animated `NavRailState` (248 px / 64 px, 25 ms stagger, sliding tile, narrow auto-collapse, reduced motion), WCAG 2.2 AA contrast tests across Light, Dark, High Contrast, and 5 named palettes, `ui-gallery` binary. | Interactive pointer drag-to-resize, pointer brush-zoom dragging, and interactive inline form modals inside `winit` are keyboard/service-driven; visual presentation in a live X11/Wayland/macOS/Windows compositor has not been inspected by eye in headless CI. |
| Desktop GUI (`src/gui`, Section 6.4) | All 14 screens wired to `LogforgeService` with empty/error/ready overlays, Search facets + timezone selector + detail/pivot view + `apply_pivot_filter` + `undo_last`, Detections ATT&CK heatmap, Alerts triage & event inspector, Cases Markdown timeline preview, Settings section filter, About tabs with searchable offline `docs/USAGE.md`, Sonix Devs logo loader, external URL confirmation dialog, and file drag-and-drop ingestion. | Headless `GuiApp::render_frame` verified across all 14 screens in CI; live desktop window appearance is unverified until run on a workstation display. Full mouse hit-testing for every secondary table/chart toolbar button (`[Table] [CSV] [PNG]`, inline form editors) remains partial compared to CLI equivalents. |
| Terminal UI (`src/tui`, Section 6.5) | Full-screen `crossterm` TUI across all 14 screens with collapsible rail, badges, command palette (`Ctrl+K`), live search (`/`), alert ack/close (`a`/`c`), saved-query execution (`r`), rule toggle (`t`), notification read (`m`), retention dry-run (`x`), demo load (`d`), TrueColor / ANSI-16 / `NO_COLOR` / `--monochrome`. | Frame generation and key handling verified in CI tests; interactive TTY resize behavior awaits manual terminal session check. |
| Benchmarks (`benches/pipeline_bench.rs`, Section 5) | Measured on `ubuntu-latest` CI: 1,000,000-line batch ingest (`51.051 s`, `19,588` events/s), 1,000,000-event indexed + FTS5 search (`912.19 ms`), 8-rule correlation per event (`108.61 µs`), RFC 5424 parse + redaction (`769.23 µs`), recorded in `docs/PERFORMANCE.md`. | Measured on shared GitHub Actions VM; dedicated workstation hardware numbers can be appended via `make bench`. |
| Visual assets (Section 11) | Runtime missing-file tolerance verified; `assets/brand/sonix-devs.png` wired into README and About screen. | App icons (`assets/icon/*`), SVG diagrams (`docs/images/*.svg`), and demo screenshots (`docs/images/screenshot-*.png`) await maintainer creation. |

## Core subsystem and hygiene checks

- Zero-comment check (`./scripts/check-no-comments.sh`): enforced in `make check` and CI `lint`.
- Module size ceiling: every `.rs` file in `src/`, `tests/`, and `benches/` is under 600 lines.
- SQL schema & store tests (`src/store/src/lib.rs`): `migration_creates_all_twenty_nine_schema_tables`, `audit_hash_chain_detects_edits_deletions_and_reordering`, `retention_dry_run_matches_real_run_deleted_rows_exactly`.
- Parsers & fuzz targets (`src/parse/src/parsers/mod.rs`, `src/cli/tests/fuzz_parsers.rs`): all 7 parsers + 7 deterministic fuzz targets.
- Query compiler & SQL safety (`src/query/src/lib.rs`): `valid_corpus_compiles_with_bound_parameters_only`, `invalid_corpus_reports_exact_byte_positions`, `sql_metacharacters_never_enter_sql_text`.
- Capability matrix (`src/cli/tests/acceptance.rs`): `capability_matrix_and_case_export_integrity_across_cli_tui_and_gui`.
