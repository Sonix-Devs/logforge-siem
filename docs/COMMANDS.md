# CLI Command Reference

Every scriptable command accepts `--db <path>` (`LOGFORGE_DB`) and `--format table|json|csv`.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `2` | Validation, query syntax, or non-loopback listener error |
| `3` | Requested record not found |
| `4` | Audit hash chain verification failed (`audit verify`) |
| `5` | SQLite storage or filesystem I/O error |
| `6` | Input parse or serialization error |

## Commands

- `logforge gui` — launch desktop application.
- `logforge tui [--monochrome]` — launch full-screen terminal UI.
- `logforge source add|list|show|enable|disable|remove|test` — manage log sources and preview parser auto-detection.
- `logforge ingest file|dir|status` — ingest files, directories, or view pipeline counters.
- `logforge search "<query>" [--from] [--to] [--tz] [--limit] [--format]` — search normalized events.
- `logforge query save|list|run|delete|export|import` — manage saved queries.
- `logforge schema parser list|show|test` — inspect built-in parsers and test sample lines.
- `logforge rule add|edit|test|enable|disable|list|export|import|history` — manage detection rules, run dry-run tests, and diff/import rule packs.
- `logforge alert list|show|ack|close|assign|note|link-case` — manage the alert queue.
- `logforge case create|list|show|note|task|export` — manage cases, checklists, notes, and Markdown/HTML/JSON/CSV exports.
- `logforge dashboard list|show|export` — inspect and export custom dashboards.
- `logforge retention set|show|run [--dry-run]` — configure retention policies and run dry-run or live pruning.
- `logforge storage show|vacuum|check` — inspect table/source bytes, run `VACUUM`, or run `PRAGMA integrity_check`.
- `logforge notifier run|install|uninstall|status` — manage per-user background notifications.
- `logforge audit verify|show` — verify the SHA-256 hash chain or inspect recent audit rows.
- `logforge config get|set|list|export|import|theme` — view, validate, or export settings.
- `logforge backup create|restore` — create or restore online SQLite backups.
- `logforge demo load|clear` — load or remove synthetic `[DEMO]` data.
- `logforge doctor` — run offline health diagnostics.
- `logforge version` — print version, OS, and architecture.
- `logforge completions <bash|zsh|fish|powershell|elvish>` — emit shell completions.
- `logforge manpage` — emit ROFF manual page.
