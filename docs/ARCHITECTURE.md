# Architecture

![Architecture diagram](images/architecture.svg)

![Processing flow](images/flow.svg)

## Workspace crates and inward dependency rule

LogForge-SIEM is organized into 13 Cargo crates under `src/`:

- `src/core` (`logforge-core`): domain records, `AppConfig`, `Clock`, and `LogforgeError`.
- `src/query` (`logforge-query`): query lexer, parser, AST evaluator, and parameterized SQL compiler.
- `src/store` (`logforge-store`): SQLite WAL connection, embedded migrations, FTS5 triggers, retention, online backup, and SHA-256 `audit_log`.
- `src/parse` (`logforge-parse`): 7 log parsers, format detector, UTC timestamp normalizer, secret redactor, local enricher, and dedup hasher.
- `src/ingest` (`logforge-ingest`): bounded `sync_channel` intake queue, resume-offset file reader/tailer, directory globber, and loopback TCP/UDP/HTTP listeners.
- `src/detect` (`logforge-detect`): stateful correlation engine across 6 rule types, rule packs, dry-run tester, and ATT&CK coverage mapper.
- `src/report` (`logforge-report`): Markdown, HTML, JSON, and CSV report and view exporters.
- `src/notify` (`logforge-notify`): quiet-hours evaluation, secret-free notification formatter, and per-user autostart manager.
- `src/service` (`logforge-service`): single application façade invoked by every front end.
- `src/ui` (`logforge-ui`): from-scratch design system, `Canvas`, tokens, WCAG contrast, charts, tables, and animated navigation rail.
- `src/gui` (`logforge-gui`): native desktop front end using `winit` + `softbuffer` strictly as a window/framebuffer host.
- `src/tui` (`logforge-tui`): full-screen keyboard-first terminal UI over `crossterm`.
- `src/cli` (`logforge-cli`): `logforge` binary, subcommands, completions, and manpage generator.

Front ends (`gui`, `tui`, `cli`) call only `logforge-service` and `logforge-ui`. Zero SQL queries exist outside `src/store`.

## Concurrency and backpressure design

1. **Bounded intake queue:** `logforge-ingest` wraps `std::sync::mpsc::sync_channel(queue_capacity)`. Reader threads and optional loopback listener threads push `RawIntakeItem` records onto the queue.
2. **Backpressure policies:**
   - `BlockReader` (`block_reader`, default): `SyncSender::send` parks the producer thread when the queue is full so zero log lines are lost.
   - `DropNewest` (`drop_newest`): `SyncSender::try_send` drops incoming lines immediately on `Full` and increments an atomic/locked per-source counter later flushed to `sources.dropped_count` and `ingest_stats`.
3. **Single SQLite writer:** `LogforgeService` serializes database writes and correlation state transitions through one `Mutex<ServiceState>` over a SQLite connection in `WAL` mode (`busy_timeout = 5000 ms`, `synchronous = NORMAL`, `foreign_keys = ON`). Separate CLI or TUI processes reading or mutating the same database coordinate safely via SQLite's WAL locks, making service changes visible across front ends well under two seconds.
4. **Bounded memory:** Lines are truncated on UTF-8 boundaries at `raw_line_limit_bytes` (`16384` by default), search queries require explicit `LIMIT`, and tables virtual-scroll visible rows only.
