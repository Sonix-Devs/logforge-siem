# Changelog

All notable changes to LogForge-SIEM are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0-dev] - 2026-11-28

### Added

- An application icon pack: PNGs from 16 to 1024, a Windows `.ico`, an macOS
  `.icns`, a Linux `.desktop` entry with hicolor sizes, and the vector mark.
  The window title bar and taskbar read the same files, the About page and the
  first-run splash draw the mark through the app's own vector path, and the
  Windows binary carries the icon and a version resource.
- A Windows-styled screenshot set rendered by the headless `ui-gallery`
  renderer on the CPU glass path, twelve screens in dark and light glass plus
  solid dashboard and settings, at two scales inside a window frame. CI
  publishes them together with a contact sheet and a `MANIFEST.txt` as the
  `gallery` artifact.
- A 1280 by 640 social preview drawn from the real mark.
- Editable seven-page `docs/diagrams/logforge-siem.drawio` workbook and a
  standard-library builder, `docs/diagrams/generate.py`, with geometry,
  edge-anchor and text-fit checks.
- Seven rendered `docs/images/*.svg` diagrams, one per workbook page, checked
  for drift by `scripts/check-diagrams.sh`.
- Colourful icon mode beside the default Monochrome one, with
  `icons.mode` and per-category `icons.overrides` in the config file, shared
  by Settings, the TUI and `logforge config icons`.
- `logforge config icons mode|set|show|reset` for the same setting from a
  terminal.
- A column chooser, column reordering, row and cell copy, and CSV and JSON
  export of the visible view in the window.
- An in-window toast that shows a notification when no desktop notifier is
  available.
- macOS and Windows desktop banner delivery through `osascript` and
  `powershell`, alongside the existing Linux `notify-send` path.
- libFuzzer targets for the query lexer, the query parser and compiler, and
  all seven line parsers, plus a deterministic hostile-input test that runs on
  stable CI.
- A release workflow that builds Linux, macOS and Windows binaries, writes a
  SHA-256 checksum for each, attaches a build provenance attestation, and
  drafts the GitHub release.
- Benchmarks for the first CLI output, the first TUI and GUI frames, the
  terminal cold start, search median and p99, point lookup and the resident
  set of each front end, with a regression gate.

### Changed

- The interface has no brand colour. `ThemeTokens` is built around neutral
  surfaces with a white or `#1E1E1E` canvas and a darker navigation rail;
  `PaletteName`, the ink-blue fill and the gold highlight are gone.
- Interface text is drawn from embedded Inter and JetBrains Mono outlines with
  anti-aliased, sub-pixel positioning and a cached glyph atlas, replacing the
  eight-by-eight bitmap font. Every label is measured before layout so it
  truncates with an ellipsis instead of overflowing.
- Navigation and action icons are vector line paths on a twenty-four unit grid
  with a single stroke weight, replacing the two-letter codes.
- Canvas drawing gained coverage-based anti-aliased strokes, circles and
  polygons, and a shared blend primitive.
- The product images are composed on a black millimetre grid at twice the
  size, with a soft window shadow, and rendered by `ui-gallery --readme` into
  one folder.
- The seven diagram pages and the social preview are drawn from the neutral
  palette.
- Typing works in every text field after a click, the search box commits on
  Enter, and the command palette filters on both the screen name and its id.
- Undo covers navigation, query changes, column sorts and column moves.
- Keyboard shortcuts are documented in `docs/USAGE.md` and match what the
  window answers to.
- The version is `0.1.0-dev` across the workspace and every crate inherits it.

### Fixed

- A six-byte non-ASCII value in `icons.overrides` aborted the process inside
  the painter. `Rgba::from_hex` now checks for six ASCII hex digits before it
  slices.
- Notification text built the Windows banner by splicing the title and summary
  into a PowerShell string. Both now travel through the child environment, and
  the event kind is filtered and bounded like the record label already was.
- The Settings filter and the About guide search narrowed their lists from a
  string no keystroke could reach. Both take typing and focus now.
- A column header was drawn as sortable and nothing happened. It sorts, flips
  on a second click and is checked after the resize edge.
- `KNOWN_ISSUES.md` claimed macOS and Windows banner delivery that did not
  exist; the code was brought up to the document.
- The benchmark gate rejected a run whose TUI resident set read 8.41 MB
  against a 5.89 MB baseline while every other metric rose by the same
  fraction. Resident memory now carries a noise floor, and a real jump to
  18 MB or 20 MB is still rejected.

### Security

- Icon colours set through `AppConfig.icons` are validated before they are
  stored: the category must be one of the fourteen navigation ids and the
  value must be six hex digits. A bad entry is refused with the field named
  rather than saved and painted later.
- A timestamp column that does not parse reads as the Unix epoch rather than
  failing, which hides damage to a hand-edited database. The trade and the
  reason it stands are recorded in `docs/THREAT_MODEL.md`.
- The query parser refuses an expression that nests deeper than 64 levels, so
  a query built from thousands of parentheses or `NOT` operators returns a
  syntax error instead of overflowing the stack.
- Redaction patterns supplied through the admin bundle are bounded to 64
  patterns, 4 KiB of pattern text each, and the regex engine's 4 MiB compiled
  size limit, so a pattern with nested repetition can no longer stall ingest.
- The default redactor no longer calls `expect`, removing the last panic on
  the ingest path.
- Every release artifact ships with a SHA-256 checksum and a build provenance
  attestation.

### Added

- 13-crate Rust workspace (`core`, `store`, `ingest`, `parse`, `detect`,
  `service`, `query`, `report`, `notify`, `ui`, `gui`, `tui`, `cli`).
- SQLite WAL storage engine with embedded migration `0001_initial.sql`, FTS5
  full-text index, online backup and restore, retention dry-run and execution,
  and a SHA-256 hash-chained `audit_log`.
- Seven built-in parsers (RFC 3164, RFC 5424, JSON lines, CEF, LEEF,
  Nginx/Apache combined, key=value), sample format auto-detection, UTC
  timestamp normalization, secret and Luhn redaction, deduplication, and local
  asset, CIDR and watchlist enrichment.
- Bounded intake queue (`block_reader` and `drop_newest` policies),
  resume-offset file tailing with rotation detection, directory glob ingestion,
  and opt-in loopback-only TCP, UDP and HTTP listeners.
- Parameterized query language compiler supporting boolean logic, wildcards,
  ranges, relative and explicit timestamps, IPv4 and IPv6 CIDR matching,
  `exists:field`, and FTS5 `MATCH`.
- Stateful correlation engine across six rule types with SQLite window
  persistence across restarts, a dry-run rule tester, a starter rule pack, and
  MITRE ATT&CK coverage reporting.
- A design system written from scratch (`src/ui`) with `ui-gallery`, WCAG 2.2
  AA contrast verification, custom charts and tables, and an animated
  collapsible navigation rail.
- Desktop GUI (`src/gui`), full-screen Terminal UI (`src/tui`), and a
  scriptable CLI (`src/cli`) with `--format table|json|csv`, shell
  completions, man page generation, and a seeded demo dataset.
