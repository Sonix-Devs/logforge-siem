# Configuration Reference

Settings are persisted in the `settings` SQLite table under key `app_config` and validated before saving.

| Setting | Default | Validation / Allowed Values | Override |
|---|---|---|---|
| `database_path` | OS local data dir `logforge-siem/logforge.db` | Writable filesystem path | `--db`, `LOGFORGE_DB` |
| `theme` | `light` | `light`, `dark`, `follow_system`, `high_contrast` | `logforge config theme` |
| `text_scale_percent` | `100` | `100..=200` | `logforge config set text_scale_percent` |
| `reduced_motion` | `false` | `true`, `false` | `logforge config set reduced_motion` |
| `rail_expanded` | `true` | `true`, `false` (auto-collapsed below `960 px`) | `[` shortcut |
| `queue_capacity` | `8192` | `1..=1000000` | `logforge config set queue_capacity` |
| `drop_policy` | `block_reader` | `block_reader`, `drop_newest` | `logforge config set drop_policy` |
| `default_rate_limit_lps` | `50000` | `>= 1` | Source configuration |
| `default_timezone` | `UTC` | Valid IANA zone (`UTC`, `Europe/Athens`, ...) | `--tz` |
| `raw_line_limit_bytes` | `16384` | `256..=1048576` | Validated in `AppConfig` |
| `dedup_bucket_seconds` | `60` | `>= 1` | Validated in `AppConfig` |
| `tcp_syslog_enabled` | `false` | Loopback bind (`127.0.0.1:5514`) only | Off by default |
| `udp_syslog_enabled` | `false` | Loopback bind (`127.0.0.1:5514`) only | Off by default |
| `http_jsonl_enabled` | `false` | Loopback bind (`127.0.0.1:8514`) only | Off by default |
| `quiet_hours_start` / `end` | `None` | `0..=23` UTC hour | Notification settings |
