# Security Architecture

LogForge-SIEM processes untrusted, attacker-controlled log lines locally on an analyst workstation. Every trust boundary is designed so hostile log input cannot execute code, corrupt SQL queries, exfiltrate data, expose redacted secrets, or silently alter historical records.

## 1. Zero-telemetry, offline-first operation

- The binary links zero HTTP client or telemetry libraries and sends zero outbound packets.
- Enrichment (asset inventory, CIDR classification, allow/deny/watchlists) runs strictly against tables inside the local SQLite database.
- External repository links on the About screen (`https://github.com/Sonix-Devs/logforge-siem` and the issue chooser) never open automatically; `GuiApp::request_github_link` displays a confirmation dialog showing the exact destination URL and, for bug reports, the sanitized diagnostic summary (`version`, `os`, `arch`, `ListenersOff`) before any external browser action can be taken.

## 2. Loopback-only network intake

- All three network intake listeners (`tcp_syslog_enabled`, `udp_syslog_enabled`, `http_jsonl_enabled`) are disabled (`false`) by default.
- Before binding any socket or saving `AppConfig`, `validate_loopback_bind` parses the socket address and checks `SocketAddr::ip().is_loopback()` (`127.0.0.1` or `::1`). Any attempt to bind `0.0.0.0`, `::`, or a LAN interface fails immediately with `LogforgeError::LoopbackOnly`.

## 3. Pre-storage secret redaction

- `logforge_parse::Redactor` runs during parsing before any row is written to `events`, `events_fts`, or `malformed_events`.
- Default patterns scrub:
  - `Authorization: Bearer <token>` and JWT-shaped credentials (`[REDACTED:TOKEN]`)
  - Key-value password, secret, and API key assignments (`[REDACTED:SECRET]`)
  - PEM private key blocks (`[REDACTED:PRIVATE_KEY]`)
  - 13-to-19-digit payment card candidates passing a Luhn checksum check (`[REDACTED:CARD]`)
- Scrubbed events set `redacted = 1` and record the affected field names in `redacted_fields_json`. Original secret bytes never touch disk, FTS5 tokens, notifications, or CSV/JSON/Markdown/HTML exports.

## 4. SQL injection immunity and parser memory safety

- `logforge-query` lexes and parses queries into a typed `Expr` AST, validates field identifiers against an explicit schema allowlist (or bound `json_extract(e.fields_json, ?)` paths), and emits only `?` placeholders paired with `SqlParam::Text` or `SqlParam::Int` values. FTS5 terms are double-quote escaped before binding to `events_fts MATCH ?`.
- No `unsafe` blocks are used across the workspace. Every log parser handles arbitrary, truncated, and non-ASCII UTF-8 input without panicking and enforces `raw_line_limit_bytes` truncation on valid UTF-8 boundaries.
- `Redactor::with_patterns` is the only place an operator's regularity comes in from outside, and it is bounded: at most 64 patterns, at most 4 KiB of pattern text each, and the engine's own 4 MiB compiled size limit. A pattern that exceeds a bound is refused by name instead of compiled.
- Fuzz targets `query_lexer`, `query_parser`, and `event_line_parsers` live in `fuzz/` and run under `cargo fuzz`. Because stable CI cannot run libFuzzer, the same inputs are also a deterministic workspace test: each seed with a glyph inserted at every position, nesting to 1024 levels, 64 KiB tokens, unterminated quotes and escapes, every ASCII control character, and the bidi override characters. A parse returns a draft or an error; it does not panic.

## 5. Tamper-evident SHA-256 `audit_log` chain

- Every state-changing operation in `LogforgeService` (source changes, file ingestion, saved queries, rule edits/imports, alert triage, case updates, retention runs, backups, notifier setup, config updates, demo load/clear) appends a row to `audit_log`.
- Row `id` computes `row_hash = SHA-256(le_i64(id) || "|" || created_at || "|" || actor || "|" || action || "|" || summary || "|" || prev_hash)`, anchored at `"GENESIS"` for row `1`.
- `logforge audit verify` checks contiguous row IDs, `prev_hash` linkage, and recomputed `row_hash` digests, reporting the exact `row_id` of any edited, deleted, or reordered entry.

## 6. Least-privilege notifications and supply-chain hygiene

- `logforge notifier install` writes only per-user autostart entries (`~/.config/autostart/`, `~/Library/LaunchAgents/`, or `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\`), requiring no root or administrator privileges.
- `sanitize_notification_text` emits only event category, severity label, record ID, and bounded summary metadata—never raw log lines or extracted credentials. It strips control characters and caps the label at 96 characters.
- The banner is delivered by running `notify-send`, `osascript` or `powershell` with the text as an argument, never by building a shell string. The Windows script is a fixed `concat!` constant that reads `LOGFORGE_TITLE` and `LOGFORGE_SUMMARY` from the child environment, so a quote or a `$(...)` in a log field cannot leave the string it is in.
- GitHub Actions workflows default to `permissions: contents: read`, pin every third-party action to a 40-character commit SHA, run CodeQL and OpenSSF Scorecard, and enforce permissive-only crate licenses via `cargo-deny` (`deny.toml`) and `dependency-review`.

## 7. Operator-supplied appearance is bounded too

Icon colours are the one piece of appearance an operator can type, and they
reach a painter that runs on every frame, so they are treated as input rather
than as a preference:

- `AppConfig::validate` refuses a category that is not one of the fourteen
  navigation ids and a value that is not six hex digits, with the field named.
  The GUI, the TUI and `logforge config icons set` all save through
  `LogforgeService::update_config`, so the check cannot be bypassed by picking
  a different front end.
- The stored value is never used as a shell string, a path or a format string.
  It is parsed to three bytes and then blended towards white or black in RGB
  until it clears 3 to 1 against the rail, the raised tile and the hover fill,
  which bounds both what is drawn and how far a hostile value can push the
  palette.
- A value that does not parse at paint time falls back to the theme's text
  colour, so a hand-edited config file with garbage in `icons.overrides` paints
  monochrome icons instead of failing a frame.

The full unit-by-unit audit that produced this section, including its one open
finding, is in `docs/THREAT_MODEL.md`.
