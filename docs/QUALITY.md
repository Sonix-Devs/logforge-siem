# Quality and Verification Matrix

Current project status: **Verified in CI across Ubuntu, Windows, and macOS** (live desktop compositor rendering and 1M-line local benchmark numbers remain documented in `docs/KNOWN_ISSUES.md`).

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

## Core subsystem and UI test suites

- SQL schema & store tests (`src/store/src/lib.rs`): `migration_creates_all_twenty_nine_schema_tables`, `audit_hash_chain_detects_edits_deletions_and_reordering`, `retention_dry_run_matches_real_run_deleted_rows_exactly`.
- Parsers & fuzz targets (`src/parse/src/parsers.rs`, `src/cli/tests/fuzz_parsers.rs`): `all_seven_parsers_normalize_valid_lines_and_reject_malformed_without_panic` + `fuzz_target_rfc3164`, `fuzz_target_rfc5424`, `fuzz_target_json_lines`, `fuzz_target_cef`, `fuzz_target_leef`, `fuzz_target_web_combined`, `fuzz_target_key_value`.
- Timestamps (`src/parse/src/timestamp.rs`): `same_instant_in_three_timezone_formats_normalizes_to_one_utc_value`, `syslog_missing_year_dst_gaps_overlaps_and_skew_are_handled`.
- Query language (`src/query/src/lib.rs`): `valid_corpus_compiles_with_bound_parameters_only`, `invalid_corpus_reports_exact_byte_positions`, `sql_metacharacters_never_enter_sql_text`.
- Backpressure & tailing (`src/ingest/src/lib.rs`): `drop_newest_policy_counts_exact_dropped_lines`, `block_reader_policy_preserves_every_line_across_threads`, `non_loopback_listener_address_is_rejected`, `file_tail_resumes_from_offset_and_detects_rotation`.
- Design system, WCAG contrast & navigation rail (`src/ui`): `wcag_22_aa_contrast_passes_in_every_theme_and_palette`, `severity_and_categorical_data_colors_have_3_to_1_surface_contrast`, `nav_rail_staggers_labels_slides_tile_and_honors_narrow_and_reduced_motion`, `data_table_state_supports_sorting_resizing_reordering_and_rendering_at_multiple_sizes`.
- Capability matrix (`src/cli/tests/acceptance.rs`): `capability_matrix_and_case_export_integrity_across_cli_tui_and_gui`.
