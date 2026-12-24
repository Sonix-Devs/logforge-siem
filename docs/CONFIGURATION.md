# Configuration

Settings live inside the database, so each database file has its own. There is no config file that LogForge reads on its own.

## Choosing the database

Pass `--db <path>` or set `LOGFORGE_DB`. The flag wins. Without either, the file is `logforge-siem/logforge.db` in your local data directory:

- Linux: `~/.local/share/`
- macOS: `~/Library/Application Support/`
- Windows: `%LOCALAPPDATA%\`

## Reading and changing settings

```bash
logforge config list
logforge config list --format json
logforge config get theme
logforge config set queue_capacity 20000
```

`config list` prints a one line summary, or everything with `--format json`. `config get` takes a top level name and prints it as JSON, so strings come with quotes. Names with dots such as `icons.mode` are not found (exit code 3).

`config set` accepts only these six names. Any other name exits with code 3.

| Name | Values |
|---|---|
| `theme` | `light`, `dark`, `follow_system` (or `system`), `high_contrast` (or `contrast`) |
| `drop_policy` | `block_reader` (or `block`), `drop_newest` (or `drop`) |
| `queue_capacity` | 1 to 1000000 |
| `text_scale_percent` | 100 to 200 |
| `default_timezone` | An IANA name such as `Europe/Athens`, or `UTC` |
| `reduced_motion` | `true` or `1` turns it on. Anything else, including `yes`, turns it off |

## All settings

To change a setting that `config set` does not cover, use a settings bundle (below).

| Name | Default | What it does |
|---|---|---|
| `database_path` | see above | Always replaced by the path you opened |
| `theme` | `light` | `follow_system` currently looks the same as `light` |
| `icons` | monochrome | Icon colour mode and overrides |
| `density_compact` | `false` | Stored but not used |
| `text_scale_percent` | `100` | Shown in Settings but does not resize text |
| `reduced_motion` | `false` | Stops the navigation rail animating |
| `rail_expanded` | `true` | Navigation rail open at start |
| `last_screen` | `overview` | Screen shown at start |
| `queue_capacity` | `8192` | Intake queue size |
| `drop_policy` | `block_reader` | What happens when the queue is full |
| `default_rate_limit_lps` | `50000` | Recorded on new sources but not enforced |
| `default_timezone` | `UTC` | Zone for new file sources and times without one |
| `raw_line_limit_bytes` | `16384` | Longer lines are cut. Range 256 to 1048576 |
| `dedup_bucket_seconds` | `60` | Window for merging repeated events. Must be above 0 |
| `default_rule_window_seconds` | `300` | Not used. `rule add` defaults to 120 |
| `default_suppression_seconds` | `600` | Not used. `rule add` sets 300 |
| `tcp_syslog_enabled`, `udp_syslog_enabled`, `http_jsonl_enabled` | `false` | Reported by `doctor`. They do not open a socket |
| `tcp_syslog_bind`, `udp_syslog_bind` | `127.0.0.1:5514` | Must be a loopback address, even when disabled |
| `http_jsonl_bind` | `127.0.0.1:8514` | Same rule |
| `quiet_hours_start`, `quiet_hours_end` | none | Hour from 0 to 23, in UTC |
| `log_level` | `info` | Stored but not used |

Quiet hours need both values. Equal values do nothing, and a start later than the end wraps past midnight. They only hold back new notifications about alerts and dropped lines. Alerts are still created.

## Theme and icon colours

```bash
logforge config theme dark
logforge config icons mode colourful
logforge config icons set alerts "#FF6B6B"
logforge config icons show
logforge config icons reset
```

The mode is `monochrome` (or `mono`, `plain`) or `colourful` (or `colorful`, `colour`, `color`). Setting a colour switches to colourful. Colours are six hex digits, with or without `#`. `reset` removes your colours but keeps the mode.

These are the categories and their default colours. A colour that is hard to see is lightened or darkened on screen, while the stored value stays the same.

| Category | Light theme | Dark theme |
|---|---|---|
| `overview`, `search` | `#3E86D8` | `#4A9EFF` |
| `saved_queries` | `#4C7FC4` | `#6FA8FF` |
| `sources` | `#2A9387` | `#3DD6C4` |
| `schema` | `#4F8A54` | `#8FD694` |
| `detections` | `#9B71CE` | `#C08CFF` |
| `alerts` | `#D85A5A` | `#FF6B6B` |
| `cases` | `#AA7838` | `#FFB454` |
| `dashboards` | `#3C9255` | `#5ADB7F` |
| `retention` | `#9A6B34` | `#D9A05B` |
| `notifications` | `#BF6F41` | `#FF9558` |
| `audit` | `#7C8490` | `#9AA4B2` |
| `settings` | `#848484` | `#A0A0A0` |
| `about` | `#6E6E6E` | `#B0B0B0` |

## Settings bundles

```bash
logforge config export bundle.json --db work.db
logforge config import bundle.json --db work.db
```

A bundle is JSON with four keys: `config`, `redaction_patterns`, `retention_policies` and `category_colors`. Edit the values under `config` and import it again. All four keys and every setting except `icons` must be present. Broken JSON or a missing key exits with code 6, and an invalid value exits with code 2.

Importing replaces the settings and updates retention policies and colours with matching names. Entries not in the file are kept.

Custom redaction patterns are not saved by import. They apply only inside the process that imported them, so a later `ingest` command uses the four built in patterns. See the [security model](SECURITY_MODEL.md).

`examples/configs/default_config.json` shows the default settings. It is not a bundle, so it cannot be imported.

## Retention

```bash
logforge retention set --group default --max-age-days 30 --max-events 5000000
logforge retention run --dry-run
```

`retention set` replaces the whole policy. Any limit you leave out is cleared, so the first command above without `--max-events` would remove the event cap. Nothing runs on a timer.

## Backups

`logforge backup create <path>` copies the whole database, and `logforge backup restore <path>` overwrites the open one after an integrity check. Close other `logforge` processes before restoring. A bundle holds settings only, with no events, rules or cases.
