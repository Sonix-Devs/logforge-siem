# Changelog

All notable changes to LogForge-SIEM are documented in this file.

The format follows Keep a Changelog and Semantic Versioning.

## [Unreleased]

### Added

- Editable 7-page `docs/diagrams/logforge-siem.drawio` diagram workbook and standard-library builder `docs/diagrams/generate.py` with geometry, edge-anchor, and text-fit checks.
- Seven rendered `docs/images/*.svg` diagrams produced by `docs/diagrams/generate.py`, one per workbook page, checked for drift by `scripts/check-diagrams.sh`.

### Changed

- The interface has no brand colour: `ThemeTokens` is rebuilt around neutral
  surfaces with a white or `#1E1E1E` canvas and a darker navigation rail, and
  `PaletteName`, the ink-blue fill and the gold highlight are deleted.
- Icons are monochrome by default and take the text colour; `icons.mode` and
  per-category `icons.overrides` in the config file add an optional Colourful
  mode that Settings, the TUI and `logforge config icons` all share.
- The seven diagram pages and the social preview are drawn from the neutral
  palette, and `docs/DESIGN.md` records the new tables.
- Interface text is drawn from embedded Inter and JetBrains Mono outlines with anti-aliased, sub-pixel positioning and a cached glyph atlas, replacing the eight by eight bitmap font; every label is measured before layout so it truncates with an ellipsis instead of overflowing.
- Navigation and action icons are vector line paths on a twenty four unit grid with a single stroke weight, replacing the two letter codes.
- Canvas drawing gained coverage-based anti-aliased strokes, circles and polygons, and a shared blend primitive.
- Product images are composed on a black millimetre grid at twice the size, with a soft window shadow, and rendered by `ui-gallery --readme` into one folder; a workflow job uploads them as the `readme-images` artifact.

### Security

- Icon colours set through `AppConfig.icons` are validated before they are
  stored: the category must be one of the fourteen navigation ids and the value
  must be six hex digits. A bad entry is refused with the field named rather
  than saved and painted later.
- A timestamp column that does not parse reads as the Unix epoch rather than
  failing, which hides damage to a hand-edited database. The trade and the
  reason it stands are recorded in `docs/THREAT_MODEL.md`.
- The query parser refuses an expression that nests deeper than 64 levels, so a query built from thousands of parentheses or `NOT` operators returns a syntax error instead of overflowing the stack. Found by the new hostile input test.

- Redaction patterns supplied through the admin bundle are now bounded to 64 patterns, 4 KiB of pattern text each, and the regex engine's 4 MiB compiled size limit, so a pattern with nested repetition can no longer stall ingest.
- The default redactor no longer calls `expect`, removing the last panic on the ingest path.
- Added libFuzzer targets for the query lexer, the query parser and compiler, and all seven line parsers, plus a deterministic hostile-input test that runs on stable CI.
- Rebuilt all seven diagram pages on a 20 px grid with fixed card sizes, gutter-routed edges and labels placed on their own edge, so nothing overlaps and no text or label is clipped.
- Streamlined documentation and contributor guide (`CONTRIBUTING.md`, `docs/KNOWN_ISSUES.md`, `docs/INSTALLATION.md`) and consolidated release instructions into `CONTRIBUTING.md`.
- Updated `README.md`, `Makefile` (`make demo`, `make run`, `make run-tui`), `scripts/demo.sh`, and `docs/TROUBLESHOOTING.md` with step-by-step quick-start workflows across GUI, TUI, and CLI.

## [0.1.0-dev] - 2026-11-28

### Added

- 13-crate Rust workspace (`core`, `store`, `ingest`, `parse`, `detect`, `service`, `query`, `report`, `notify`, `ui`, `gui`, `tui`, `cli`).
- SQLite WAL storage engine with embedded migration `0001_initial.sql`, FTS5 full-text index, online backup/restore, retention dry-run and execution, and SHA-256 hash-chained `audit_log`.
- Seven built-in parsers (RFC 3164, RFC 5424, JSON lines, CEF, LEEF, Nginx/Apache combined, key=value), sample format auto-detection, UTC timestamp normalization, secret/Luhn redaction, deduplication, and local asset/CIDR/watchlist enrichment.
- Bounded intake queue (`block_reader` and `drop_newest` policies), resume-offset file tailing with rotation detection, directory glob ingestion, and opt-in loopback-only TCP/UDP/HTTP listeners.
- Parameterized query language compiler supporting boolean logic, wildcards, ranges, relative/explicit timestamps, IPv4/IPv6 CIDR matching, `exists:field`, and FTS5 `MATCH`.
- Stateful correlation engine across six rule types with SQLite window persistence across restarts, dry-run rule tester, starter rule pack, and MITRE ATT&CK coverage reporting.
- Custom from-scratch design system (`src/ui`) with `ui-gallery`, WCAG 2.2 AA contrast verification, custom charts and tables, and animated collapsible navigation rail (`248 px` / `64 px`, `25 ms` label stagger, smooth sliding active tile).
- Desktop GUI (`src/gui`), full-screen Terminal UI (`src/tui`), and scriptable CLI (`src/cli`) with `--format table|json|csv`, shell completions, man page generation, and seeded demo dataset (`demo load` / `demo clear`).
