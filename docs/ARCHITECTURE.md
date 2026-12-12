# Architecture

![The three front ends above the shared design system, the service facade and one SQLite WAL file](images/front-ends.svg)
*GUI, TUI, and CLI share `NAV_ITEMS`, themes, and one `LogforgeService` façade over a single SQLite WAL file.*

## Workspace layout and inward dependency rule

LogForge-SIEM is structured as a 13-crate Cargo workspace under `src/`, compiled with Rust `1.89` (`edition = "2021"`). Dependencies point strictly inward toward domain types and the storage/service boundary:

| Crate | Path | Responsibility |
|---|---|---|
| `logforge-core` | `src/core` | Domain types (`NormalizedEvent`, `Source`, `DetectionRule`, `Alert`, `CaseRecord`, `Dashboard`, `RetentionPolicy`, `AuditEntry`), `AppConfig`, `Clock`, and typed `LogforgeError` variants with user-facing remediation hints. |
| `logforge-query` | `src/query` | Lexer (`lexer.rs`), recursive-descent parser with byte-offset diagnostics (`parser.rs`), parameterized SQL + FTS5 compiler (`compiler.rs`), and in-memory event evaluator (`eval.rs`). |
| `logforge-store` | `src/store` | SQLite WAL storage engine (`SqliteStore`), numbered embedded migrations (`0001_initial.sql`), sources, batch event ingestion & FTS5 search, rules, alerts, cases, retention, dashboards, notifications, OKLCH category colors, and SHA-256 `audit_log`. |
| `logforge-parse` | `src/parse` | Seven format parsers (`parsers/`), confidence-scored format detector (`detect_format.rs`), timezone/DST/missing-year timestamp normalizer (`timestamp.rs`), pre-storage secret redactor with Luhn validation (`redact.rs`), and local asset/CIDR/watchlist enricher (`enrich.rs`). |
| `logforge-ingest` | `src/ingest` | Bounded `sync_channel` intake queue (`queue.rs`), byte-offset resumable file reader and directory globber (`files.rs`), and opt-in loopback-only TCP/UDP syslog and HTTP JSON lines listeners (`listeners.rs`). |
| `logforge-detect` | `src/detect` | Stateful correlation engine (`engine.rs`) implementing threshold, sequence, rate-change, first-seen, absence, and distinct-count rules with JSON-persisted windows, dry-run tester, and validated rule packs (`packs.rs`). |
| `logforge-report` | `src/report` | Deterministic case report rendering (Markdown, HTML, JSON, CSV) and table/dashboard view exporters. |
| `logforge-notify` | `src/notify` | Quiet-hours filter, secret-free notification text sanitizer, and per-user OS autostart file management (XDG `.desktop`, macOS `LaunchAgents`, Windows Startup `.cmd`). |
| `logforge-service` | `src/service` | Single application façade (`LogforgeService`) coordinating ingestion, parsing, enrichment, correlation, alerting, case timelines, retention, backups, and synthetic demo generation (`demo.rs`). |
| `logforge-ui` | `src/ui` | Zero-toolkit custom design system: `0RGB` pixel `Canvas`, WCAG 2.2 AA `ThemeTokens` and palettes, cubic easings, collapsible `NavRailState`, virtualized `DataTableState`, six chart renderers, controls, and `ui-gallery` binary. |
| `logforge-gui` | `src/gui` | Native desktop application hosting `Canvas` inside `winit` + `softbuffer` across all 14 screens, command palette, drag-and-drop file ingestion, and external URL confirmation modal. |
| `logforge-tui` | `src/tui` | Full-screen terminal interface over `crossterm` supporting TrueColor, 16-color ANSI, `NO_COLOR`, and `--monochrome` across all 14 screens. |
| `logforge-cli` | `src/cli` | `logforge` executable dispatching `--format table|json|csv` subcommands, shell completions, ROFF manpage output, `tui`, and optional `gui`. |

Front ends (`logforge-gui`, `logforge-tui`, `logforge-cli`) never import `rusqlite` or execute SQL; all persistence flows through `logforge-service` into `logforge-store`.

## End-to-end pipeline of a single log line

1. **Source acquisition (`logforge-ingest`):** A batch file read, resumable file tail (`source_offsets`), directory watch glob, or opt-in `127.0.0.1` / `::1` listener reads a UTF-8 line and submits a `RawIntakeItem` to the bounded intake queue.
2. **Backpressure accounting:** Under `BlockReader` (`block_reader`, default), producers block on `SyncSender::send` when `queue_capacity` is full. Under `DropNewest` (`drop_newest`), `try_send` drops excess items immediately and increments exact per-source counters persisted to `sources.dropped_count` and `ingest_stats`.
3. **Normalization, redaction, and enrichment (`logforge-parse`):**
   - Raw text is truncated cleanly on UTF-8 character boundaries at `raw_line_limit_bytes`.
   - `Redactor` scrubs Bearer/JWT tokens, API keys, password assignments, PEM private keys, and Luhn-verified payment card sequences before storage, recording `redacted = true` and `redacted_fields`.
   - The configured parser extracts normalized fields (`host`, `user`, `src_ip`, `dst_ip`, `src_port`, `dst_port`, `action`, `outcome`, `process`, `severity`, `message`, `fields`) and resolves timestamps into UTC (`event_ts` + `event_ts_epoch`) while keeping `original_ts` and per-source clock skew.
   - Custom `field_mappings` and `LocalEnricher` (assets, CIDR tags, allow/deny/watchlist entries) enrich `fields` offline.
   - Unparseable lines never panic; they are scrubbed, truncated, and written to `malformed_events` with the parser failure reason.
4. **Deduplication and transactional storage (`logforge-store`):** `compute_dedup_hash` hashes `(source_id, normalized fields, event_ts_epoch / dedup_bucket_seconds)`. Within a single SQLite `WAL` transaction, duplicates increment `events.duplicate_count` on the original row while unique events insert into `events` and sync into `events_fts` via SQLite triggers.
5. **Stateful correlation and alerting (`logforge-detect`):** Each newly inserted `NormalizedEvent` runs through `CorrelationEngine::evaluate_event`. Matching windows update `PersistedRuleState` (saved in `rule_state` so restarts never lose open windows). Unless suppressed in `suppressions` or within the rule's `suppression_seconds` window, `raise_or_merge_alert` creates or increments an `Alert`, links event IDs in `alert_events`, and records an in-app notification.
6. **Investigation & audit (`logforge-service` / `logforge-report`):** Analysts triage alerts, link them to `cases`, add notes and checklist tasks, and export deterministic Markdown/HTML/JSON/CSV timelines. Every mutating call appends a SHA-256 hash-chained entry to `audit_log`.

## Concurrency, SQLite WAL, and memory bounds

![Producers feeding a bounded queue, both full-queue policies, and the writer that saves byte offsets](images/ingestion.svg)
*Producers, the bounded queue, both backpressure policies, and the writer that commits one WAL batch before saving offsets.*

- **Single serialized writer per process:** `LogforgeService` guards `ServiceState` (`SqliteStore` + `CorrelationEngine` + `AppConfig`) behind `Arc<Mutex<ServiceState>>`.
- **Cross-process visibility:** SQLite connections enable `PRAGMA journal_mode = WAL`, `PRAGMA synchronous = NORMAL`, `PRAGMA foreign_keys = ON`, and `busy_timeout = 5000 ms`. Concurrent CLI queries, TUI sessions, and GUI mutations against the same `.db` file observe committed state immediately.
- **Strict memory ceilings:** Intake queues have fixed capacity (`1..=1_000_000`), lines cap at `raw_line_limit_bytes`, correlation state prunes expired window entries on every evaluation, and GUI/TUI tables render only visible viewport slices.

## Interface rendering: one shader backend, one CPU fallback

The windowed build draws the interface with a single GPU pass; the CPU canvas
in `src/ui` draws the same widgets for the gallery, the screenshots and the
tests.

- **One backend for materials.** `src/ui/src/material.rs` decides whether a
  surface is Solid or Glass and returns the recipe: tint, blur radius,
  downsample factor, edge highlight, inner shadow, specular strength and
  shadow size. The windowed renderer uploads a screenshot of the frame behind
  the surface, blurs the downsampled copy in the fragment shader, and reads
  the same recipe fields. `docs/DESIGN.md` lists the numbers.
- **Glass never stacks.** `material_for` refuses Glass on a Glass parent, and
  a backdrop is always Solid. The window is one glass layer over the desktop
  at most, which keeps the blur sampling bounded.
- **Fallbacks are decided in Rust, not in the shader.** Reduced
  transparency, high contrast and an over-budget blur all return Solid from
  `choose_look`, so the renderer has one path per surface and no branch on a
  platform capability.
- **The CPU canvas stays Solid.** It has no shader and does not fake a blur.
  `Canvas::fill_squircle` uses the closed-form scanline in
  `src/ui/src/squircle.rs`, one loop per row, so the geometry matches the GPU
  path exactly while the material does not.
- **Text is real type, not a pixel table.** `src/ui/src/text.rs` embeds Inter
  for interface text and JetBrains Mono for log text, both under the Open
  Font License, and rasterises glyph outlines with `ab_glyph` into a per
  glyph coverage cache. A glyph is positioned at a quarter pixel offset, so
  the coverage values carry the partial pixels that make an edge smooth. The
  four interface weights are separate static faces cut from the variable
  font, because the rasteriser reads one static face at a time; the same
  letter measured at the four weights differs by ink, which a test checks.
  Every widget measures its string before it lays it out, so a label that
  cannot fit is shortened with an ellipsis instead of overflowing.
- **Icons are paths, not letters.** `src/ui/src/icons.rs` holds each icon as
  segments on a twenty four unit grid with one stroke weight, drawn through
  the canvas coverage primitives, so an icon is crisp at any size and takes
  the colour it is given. A test walks every icon and fails if one is
  missing, leaves the grid, or draws nothing.
- **Anti aliasing is coverage, not a hard pixel.** `stroke_line_aa`,
  `fill_circle_aa` and `fill_polygon_aa` blend a colour by the fraction of
  a pixel it covers, and `blend_pixel` is the single place that mixes with
  what is already there.
- **Motion runs before the draw.** `src/ui/src/spring.rs` steps springs in
  fixed real-time deltas and settles to the target; the renderer reads the
  current presentation value. Nothing in the frame loop allocates.
