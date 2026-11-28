<p align="center">
  <img src="assets/brand/sonix-devs.png" alt="Sonix Devs" width="180" />
</p>

# LogForge-SIEM

[![CI](https://github.com/Sonix-Devs/logforge-siem/actions/workflows/ci.yml/badge.svg)](https://github.com/Sonix-Devs/logforge-siem/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-1E3A8A.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/Sonix-Devs/logforge-siem?include_prereleases)](https://github.com/Sonix-Devs/logforge-siem/releases)

LogForge-SIEM is a local-first security information and event management application built in Rust for solo security analysts, incident responders, detection engineers, educators, and small teams. It runs entirely on the analyst's workstation over one SQLite file in WAL mode, requires no account or external service, and exposes three complete front ends over one service layer: a custom-rendered desktop GUI, a full-screen terminal UI, and a scriptable CLI.

## What it does

- Ingests log files in batch, tails rotating files with saved byte offsets, watches directories with globs, and accepts optional loopback-only TCP syslog, UDP syslog, and HTTP JSON lines streams (all network listeners are disabled by default).
- Parses RFC 3164 syslog, RFC 5424 syslog, JSON lines, ArcSight CEF, QRadar LEEF, Nginx and Apache combined access logs, and key=value logs, with sample-based format auto-detection and custom raw-to-schema field mappings.
- Redacts passwords, Bearer tokens, private keys, and Luhn-validated payment card numbers before storage so plaintext secrets never enter SQLite tables, FTS5 indexes, or exported reports.
- Deduplicates repeated log lines within configurable time buckets, enriches events from local CSV asset lists, CIDR ranges, and watchlists, and indexes events for sub-second structured and full-text FTS5 search.
- Evaluates six correlation rule types (threshold, ordered sequence, rate change, first seen, absence, and distinct count) with persisted window state across restarts, dry-run testing, rule packs, and MITRE ATT&CK technique coverage.
- Manages deduplicated alerts, investigation cases with chronological timelines, custom dashboards, per-group retention policies with exact dry runs, online SQLite backups, per-user notifications, and a SHA-256 hash-chained audit log.

![Overview screen with synthetic demo data](docs/images/screenshot-overview.png)
*Screenshot shows labeled synthetic demo data (`logforge demo load`).*

![Navigation rail states with synthetic demo data](docs/images/screenshot-nav-rail.png)
*Screenshot shows labeled synthetic demo data (`logforge demo load`).*

## How it works

![Architecture diagram](docs/images/architecture.svg)

![Event processing flow](docs/images/flow.svg)

When one log line enters LogForge-SIEM:

1. A file reader, tailer, or loopback listener places the raw line onto the bounded intake queue (`8192` items by default). If the queue is full, it either blocks the reader (`block_reader`) or drops the newest line and increments the per-source drop counter (`drop_newest`).
2. `logforge-parse` parses the line using the source's configured parser. Lines that fail parsing are scrubbed by the redactor, truncated to `raw_line_limit_bytes` (`16384` bytes), and written to `malformed_events` with the failure reason without halting ingestion.
3. Timestamps with numeric offsets, named IANA zones, CLF brackets, or missing syslog years are normalized to UTC while keeping `original_ts` and recording per-source clock skew.
4. Custom field mappings copy raw attributes into the 12 normalized schema fields (`host`, `user`, `src_ip`, `dst_ip`, `src_port`, `dst_port`, `action`, `outcome`, `process`, `severity`, `message`, `fields`). The redactor replaces matched secrets and marks `redacted = true` with `redacted_fields`. Local enrichment tags matching assets, CIDRs, and watchlists.
5. `logforge-store` hashes the source ID, normalized fields, and `dedup_bucket_seconds` (`60` s) window. Duplicate hashes increment `duplicate_count` on the first row; unique events insert into `events` and synchronize into `events_fts`.
6. `logforge-detect` evaluates enabled rules in chronological order, persists updated correlation windows to `rule_state`, checks `suppressions`, and raises or merges an `Alert` linked to the triggering event IDs.

## Where your data ends up

All state lives in one local SQLite database file (with `-wal` and `-shm` sibling files while open):

- Linux: `~/.local/share/logforge-siem/logforge.db`
- macOS: `~/Library/Application Support/logforge-siem/logforge.db`
- Windows: `%LOCALAPPDATA%\logforge-siem\logforge.db`
- Override anywhere with `--db <path>` or `LOGFORGE_DB=<path>`.

Optional user autostart file when `logforge notifier install` is run:

- Linux: `~/.config/autostart/logforge-notifier.desktop`
- macOS: `~/Library/Application Support/LaunchAgents/dev.sonix.logforge-notifier.plist`
- Windows: `%APPDATA%\LogForge-SIEM\logforge-notifier-autostart.cmd`

## Download

Prebuilt release archives with GitHub build provenance attestations are published on the [Releases](https://github.com/Sonix-Devs/logforge-siem/releases) page:

- `logforge-siem-linux-x64.tar.gz`
- `logforge-siem-macos-arm64.tar.gz`
- `logforge-siem-windows-x64.exe`

## Install

From source with Rust `1.89` or newer:

```bash
git clone https://github.com/Sonix-Devs/logforge-siem.git
cd logforge-siem
cargo build --release --package logforge-cli --bin logforge
./target/release/logforge version
```

For headless servers without X11 or Wayland libraries:

```bash
cargo build --release --package logforge-cli --no-default-features --bin logforge
```

## Quick start

Load the seeded synthetic dataset first so every chart, alert queue, and case timeline has realistic data labeled `[DEMO]`:

```bash
logforge --db ./quickstart.db demo load
logforge --db ./quickstart.db search "severity:high OR severity:critical" --limit 20
logforge --db ./quickstart.db alert list
logforge --db ./quickstart.db case show 1
logforge --db ./quickstart.db audit verify
logforge --db ./quickstart.db tui
```

Remove all synthetic records at any time:

```bash
logforge --db ./quickstart.db demo clear
```

## Usage

Launch any of the three front ends against the same database file:

```bash
logforge gui
logforge tui
logforge ingest file examples/logs/ssh_auth.log --parser rfc5424
logforge search "action:ssh_login AND outcome:failure" --from -24h --tz UTC --format json
logforge alert ack 1
logforge case export 1 --report-format markdown --out case-1.md
```

![Search screen with synthetic demo data](docs/images/screenshot-search.png)
*Screenshot shows labeled synthetic demo data (`logforge demo load`).*

![Alerts screen with synthetic demo data](docs/images/screenshot-alerts.png)
*Screenshot shows labeled synthetic demo data (`logforge demo load`).*

![Cases screen with synthetic demo data](docs/images/screenshot-cases.png)
*Screenshot shows labeled synthetic demo data (`logforge demo load`).*

## Query language cheat sheet

| Construct | Example |
|---|---|
| Exact field match | `host:bastion01` |
| Quoted phrase | `message:"Failed password"` |
| Wildcard prefix / substring | `process:ssh*` or `fields.http_path:*../*` |
| Boolean logic and grouping | `(severity:high OR severity:critical) AND NOT user:ops` |
| Numeric comparison and range | `dst_port>=1024` or `dst_port:[80 TO 443]` |
| Relative and explicit time | `ts>=-15m` or `ts>=2026-06-01T00:00:00Z` |
| IPv4 / IPv6 CIDR match | `src_ip:10.0.0.0/8` or `src_ip:198.51.100.0/24` |
| Field existence | `exists:user` or `NOT exists:dst_ip` |
| Redacted / demo filter | `redacted:true` or `demo:true` |
| FTS5 free text | `"Accepted publickey" ssh2` |

## Detection rules

Six rule kinds run in `src/detect`:

- `threshold`: `N` matching events per optional `group_key` within `window_seconds`.
- `sequence`:2 or more ordered step queries matching the same `group_key` within `window_seconds`.
- `rate_change`: short-window event rate exceeding `factor` times the prior baseline window.
- `first_seen`: new value on `value_field` per optional `scope_field` after initial baseline observation.
- `absence`: `group_key` stops emitting matching events for `max_silence_seconds`.
- `distinct_count`: one `group_key` observed across `>= threshold` distinct `distinct_field` values in `window_seconds`.

Starter rules ship enabled out of the box and can be exported, diffed, and imported with `logforge rule export` and `logforge rule import --dry-run`.

## Configuration

Inspect, validate, and export settings from the CLI, TUI, or Settings screen:

```bash
logforge config list
logforge config set drop_policy drop_newest
logforge config set queue_capacity 16384
logforge config theme dark
logforge config export settings-backup.json
```

Every optional listener (`tcp_syslog_bind`, `udp_syslog_bind`, `http_jsonl_bind`) is `false` by default and rejects non-loopback bind addresses (`127.0.0.1` or `::1` only).

## Documentation

- [Architecture and concurrency design](docs/ARCHITECTURE.md)
- [Usage guide](docs/USAGE.md)
- [CLI command reference](docs/COMMANDS.md)
- [Configuration reference](docs/CONFIGURATION.md)
- [Storage schema and SQLite tables](docs/DATA_MODEL.md)
- [Query language specification](docs/QUERY_LANGUAGE.md)
- [Detection rules and packs](docs/DETECTION_RULES.md)
- [Installation and platform verification](docs/INSTALLATION.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Security posture](docs/SECURITY_MODEL.md)
- [Threat analysis](docs/THREAT_MODEL.md)
- [Performance benchmarks](docs/PERFORMANCE.md)
- [Quality and acceptance test matrix](docs/QUALITY.md)
- [Engineering decisions](docs/DECISIONS.md)
- [Known issues](docs/KNOWN_ISSUES.md)
- [Releasing](docs/RELEASING.md)

## Security

LogForge-SIEM runs offline, stores data locally, binds optional listeners strictly to loopback, compiles queries exclusively to bound SQLite parameters, redacts secrets prior to disk persistence, and verifies state mutations with a SHA-256 hash chain (`logforge audit verify`). Report vulnerabilities privately via [SECURITY.md](SECURITY.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before opening a pull request against `dev`. Run `make check` locally to verify formatting, Clippy, headless builds, unit and acceptance tests, and rustdoc.

## License

MIT License. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
