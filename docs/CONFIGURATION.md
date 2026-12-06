# Configuration Reference

LogForge-SIEM stores runtime configuration in the SQLite `settings` table under key `app_config` (serialized `AppConfig`). Every update runs `AppConfig::validate` before saving and appends a `config.update` entry to `audit_log`; invalid values return a typed `LogforgeError::Validation` with an actionable remediation hint and leave stored settings untouched.

## Precedence and database path resolution

1. Explicit CLI flag `--db <PATH>` overrides all defaults for that invocation.
2. Environment variable `LOGFORGE_DB` selects the SQLite file when `--db` is omitted.
3. Otherwise, `default_database_path()` resolves to `<local-data-dir>/logforge-siem/logforge.db` (`~/.local/share/logforge-siem/logforge.db` on Linux, `~/Library/Application Support/logforge-siem/logforge.db` on macOS, `%LOCALAPPDATA%\logforge-siem\logforge.db` on Windows).

Terminal rendering additionally honors `NO_COLOR` (forces monochrome output) and `COLORTERM=truecolor|24bit` (selects 24-bit RGB ANSI tokens over 16-color ANSI).

## Complete `AppConfig` settings table

| Key | Section | Default | Allowed / Validated Range | CLI / Environment Override |
|---|---|---|---|---|
| `database_path` | Data | Platform local data dir | Writable parent directory + file path | `--db <PATH>`, `LOGFORGE_DB` |
| `theme` | Appearance | `light` | `light`, `dark`, `follow_system`, `high_contrast` | `logforge config theme <THEME>` |
| `icons.mode` | Appearance | `monochrome` | `monochrome`, `colourful` | `logforge config icons mode <MODE>` |
| `icons.overrides` | Appearance | `{}` (empty) | `"<category>": "#RRGGBB"`, one entry per navigation category | `logforge config icons set <CATEGORY> <HEX>` |
| `icons` (reset) | Appearance | — | Clears every per-category override | `logforge config icons reset` |

Icons are monochrome by default: each one is drawn in the text colour of the
surface it sits on, so no theme has a tinted icon set. Setting
`icons.mode = "colourful"` gives every navigation category its own colour, and
`icons.overrides` replaces the shipped colour for a single category. `set`
turns colourful mode on, rejects a category that is not on the navigation rail,
and rejects anything that is not `#RRGGBB`. A colour that is too dark to read on
the rail, the raised travelling tile or the hover fill is lifted towards white
(dark themes) or black (light themes) until it clears 3 to 1, so a pick is
adjusted rather than silently dropped. `logforge config icons show` prints the
mode and each category's effective colour; `logforge config icons reset` clears
every override.
| `density_compact` | Appearance | `false` | `true`, `false` | `logforge config set density_compact` |
| `text_scale_percent` | Appearance | `100` | `100..=200` (percent) | `logforge config set text_scale_percent` |
| `reduced_motion` | Appearance | `false` | `true`, `false` (disables rail stagger and slide tweens) | `logforge config set reduced_motion` |
| `rail_expanded` | Appearance | `true` | `true`, `false` (starts collapsed when window width `< 960 px`) | `[` shortcut in GUI/TUI |
| `last_screen` | Launch | `"overview"` | Any `NAV_ITEMS` screen identifier | Persisted automatically on navigation |
| `queue_capacity` | Ingestion | `8192` | `1..=1_000_000` items | `logforge config set queue_capacity` |
| `drop_policy` | Ingestion | `block_reader` | `block_reader`, `drop_newest` | `logforge config set drop_policy` |
| `default_rate_limit_lps` | Ingestion | `50000` | `>= 1` lines/second | Per-source `--rate-limit` on `source add` |
| `default_timezone` | Ingestion | `"UTC"` | Valid IANA zone (`UTC`, `Europe/Athens`, `America/New_York`, ...) | `--tz <ZONE>` on `search` and `source add` |
| `raw_line_limit_bytes` | Ingestion | `16384` | `256..=1_048_576` bytes (UTF-8 boundary safe) | `SettingsBundle` JSON import |
| `dedup_bucket_seconds` | Ingestion | `60` | `>= 1` second | `SettingsBundle` JSON import |
| `default_rule_window_seconds` | Detection | `300` | `>= 1` second | `--window` on `rule add` |
| `default_suppression_seconds` | Detection | `600` | `>= 0` seconds | Rule definition JSON |
| `tcp_syslog_enabled` | Network | `false` | `true`, `false` (off by default) | `logforge config set tcp_syslog_enabled` |
| `tcp_syslog_bind` | Network | `"127.0.0.1:5514"` | Loopback socket only (`127.0.0.1:<port>` or `[::1]:<port>`) | Validated by `validate_loopback_bind` |
| `udp_syslog_enabled` | Network | `false` | `true`, `false` (off by default) | `logforge config set udp_syslog_enabled` |
| `udp_syslog_bind` | Network | `"127.0.0.1:5514"` | Loopback socket only (`127.0.0.1:<port>` or `[::1]:<port>`) | Validated by `validate_loopback_bind` |
| `http_jsonl_enabled` | Network | `false` | `true`, `false` (off by default) | `logforge config set http_jsonl_enabled` |
| `http_jsonl_bind` | Network | `"127.0.0.1:8514"` | Loopback socket only (`127.0.0.1:<port>` or `[::1]:<port>`) | Validated by `validate_loopback_bind` |
| `quiet_hours_start` | Notifications | `null` | `0..=23` UTC hour or `null` | `SettingsBundle` JSON import |
| `quiet_hours_end` | Notifications | `null` | `0..=23` UTC hour or `null` | `SettingsBundle` JSON import |
| `log_level` | Advanced | `"info"` | `"trace"`, `"debug"`, `"info"`, `"warn"`, `"error"` | `logforge config set log_level` |

## Exporting, importing, and backing up settings

- Inspect settings: `logforge config list` or `logforge config get <key>`
- Mutate a single setting: `logforge config set theme dark` or `logforge config set drop_policy drop_newest`
- Export complete settings bundle (`AppConfig`, redaction patterns, retention policies, and category color assignments):
  ```bash
  logforge config export ./settings-backup.json
  ```
- Validate and import a settings bundle:
  ```bash
  logforge config import ./settings-backup.json
  ```
- Create or restore a full online SQLite backup (including events, cases, rules, and `audit_log`):
  ```bash
  logforge backup create ./logforge-snapshot.db
  logforge backup restore ./logforge-snapshot.db
  ```
