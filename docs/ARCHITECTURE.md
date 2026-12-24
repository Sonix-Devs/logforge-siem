# Architecture

LogForge-SIEM reads log files, turns each line into an event, runs detection rules over new events and keeps everything in one SQLite file. You use it through a desktop window, a terminal UI or the `logforge` command line.

## The crates

The code is a Rust workspace of 13 crates under `src/`. The `fuzz/` directory is a separate package outside the workspace.

| Crate | What it does |
|---|---|
| `core` | Shared types, settings and errors |
| `ingest` | Reads files, holds the intake queue and the local network listeners |
| `parse` | Parses lines, redacts secrets and adds local context |
| `query` | The search language, shared by search and rules |
| `detect` | Runs the detection rules |
| `store` | All database access |
| `notify` | Notification text, quiet hours and autostart |
| `report` | Renders case reports and exports |
| `service` | Ties the lower layers together |
| `ui` | Colours, icons, widgets and drawing |
| `gui`, `tui`, `cli` | The three front ends |

The front ends call the service layer, which is where the work happens. Only the store crate uses SQLite in production code. SQLite is compiled into the program.

A service instance holds one lock, so its operations run one at a time. Separate `logforge` processes can share a database file, because SQLite runs in WAL mode and waits up to 5 seconds on a busy file. Keep the file on a local disk.

`logforge version`, `completions` and `manpage` work without opening the database. Running `logforge` with no subcommand starts the desktop window. A build without the `gui` feature refuses that and exits with code 2.

## How a line becomes an event

`ingest file`, `ingest dir`, files dropped on the window and `demo load` share one path.

First the file is read. If you don't name a source, one is created as `file:<name>`, and the parser is guessed from the first 25 non-empty lines. An existing source keeps its stored parser unless you pass `--parser`. Plain text that matches no format is guessed as JSON and ends up in the malformed list.

Each line is then cut to the raw line limit (16384 bytes by default), parsed, run through your field mappings, redacted and enriched. Enrichment tags private network addresses as `internal`, and adds asset details and watchlist hits.

The seven parsers are `rfc3164`, `rfc5424`, `json_lines`, `cef`, `leef`, `web_combined` and `key_value`.

Events are saved in one transaction. A repeat of an event in the same time bucket (60 seconds by default) only raises its duplicate count. The match covers the source, time bucket, main event fields, severity, message and extra fields. Lines that fail to parse are stored, redacted, with the reason.

Rules run after that commit, on new events only. If something fails at this later stage, the events stay saved. With `--resume`, the file position is saved only after the whole run succeeds, so a retry reads those lines again.

`--resume` and `ingest dir` make one pass and stop. They do not watch for new lines. `ingest dir` takes files matching `*.log` unless you pass `--glob`, in alphabetical order.

## Network input

The code has TCP, UDP and HTTP listeners that accept only loopback addresses, but none of the three front ends starts them. Adding or enabling a network source records it in the database and opens no socket.

The intake queue behind them holds 8192 lines by default. When it is full it either blocks the reader or drops the newest line and counts the drop.

## Searching

A search is turned into SQL with every value bound as a parameter. You get the newest matches first, along with totals, a histogram in 5 minute steps and the top hosts, users, sources and severities. A search returns at most 10000 rows. The histogram keeps only the earliest 288 steps that have matches.

## What is stored

The database has 30 application tables, plus a migration table and the tables SQLite creates for full text search.

| Area | Tables |
|---|---|
| Input | `sources`, `source_offsets`, `parsers`, `field_mappings`, `malformed_events`, `ingest_stats` |
| Events | `events`, `events_fts`, `assets`, `watchlists` |
| Detection | `saved_queries`, `rules`, `rule_versions`, `rule_state`, `suppressions` |
| Triage | `alerts`, `alert_events`, `alert_notes`, `cases`, `case_alerts`, `case_notes`, `case_tasks` |
| Operations | `retention_policies`, `dashboards`, `dashboard_panels`, `notifications`, `notification_rules`, `category_colors`, `audit_log`, `settings` |

Event times are stored in UTC, with the original text kept beside them. Full text search covers the message, host, user, both IP addresses, action, outcome, process and extra fields.

A new database gets the parser list, default notification rules, eight starter rules and one retention policy (90 days, 5,000,000 events, checked against the `default` source group).

Retention runs only when you run `logforge retention run`. An event is removed if it is too old, or past the count or byte limit for its group, counting from the newest. Add `--dry-run` to see the effect first. Deleted events leave their alerts and cases in place but lose their links. Disk space comes back after `logforge storage vacuum`.

Actions such as imports, rule changes and alert handling are written to an audit log. Each row carries a SHA-256 hash of its contents and the previous row's hash, so `logforge audit verify` can detect edits.

Use `logforge backup create` to copy a database. Copying the `.db` file by hand while it is open can miss recent writes.

## The interface

The desktop window draws on the CPU with `winit` and `softbuffer`, so it needs no GPU shaders. It and the terminal UI share navigation and theme colours. There are light, dark and high contrast themes. `follow_system` currently shows the light one.

## Related pages

- [Configuration](CONFIGURATION.md)
- [Detection rules](DETECTION_RULES.md)
- [Query language](QUERY_LANGUAGE.md)
- [Security model](SECURITY_MODEL.md)
