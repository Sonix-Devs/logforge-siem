# Usage guide

LogForge-SIEM keeps everything in one database file, shared by the command line, terminal UI and desktop window. Pick a file with `--db` or `LOGFORGE_DB`.

## Try the demo

```bash
logforge --db demo.db demo load
logforge --db demo.db search "severity:high OR severity:critical"
logforge --db demo.db alert list
```

You get made-up SSH, web, Windows and firewall logs with an attack in them, some alerts and a case. `demo clear` removes most of it. The demo saved queries and dashboard stay.

## Bring in your logs

```bash
logforge ingest file examples/logs/ssh_auth.log
logforge ingest file access.log --parser web_combined
logforge ingest dir ./logs --glob "*.log"
```

The format is guessed from the first lines. Force it with `--parser` if the guess is wrong. `schema parser list` shows the choices, and `source test` previews a file without storing anything.

Repeated events in the same minute are stored once and counted. `--resume` continues from where the last read stopped, then exits. It does not keep watching the file. `ingest dir` always resumes.

In the desktop window you can also drop a file onto it.

## Search

```bash
logforge search "host:bastion01 AND outcome:failure" --from -24h --limit 50
logforge search "action:ssh_login" --format csv
```

Results come newest first, 100 by default and at most 10,000. Use `--tz` to set the time zone. The full syntax is in [QUERY_LANGUAGE.md](QUERY_LANGUAGE.md).

Save searches you repeat:

```bash
logforge query save "Bastion failures" "host:bastion01 AND outcome:failure"
logforge query run "Bastion failures" --format json
```

## Alerts and cases

```bash
logforge alert list --status new
logforge alert ack 1
logforge alert assign 1 --to alice
logforge alert note 1 --text "Checking the auth log"
logforge case create "Brute force on bastion" --severity high
logforge alert link-case 1 --case-id 1
logforge case task 1 --add "Rotate the password"
logforge case export 1 --report-format markdown --out case-1.md
logforge alert close 1 --reason resolved
```

An alert is new, acknowledged, linked to a case or closed. Case reports can be Markdown, HTML, JSON or CSV. Rules are covered in [DETECTION_RULES.md](DETECTION_RULES.md).

## Looking after the database

```bash
logforge doctor
logforge audit verify
logforge backup create snapshot.db
logforge retention run --dry-run
logforge retention run
logforge storage vacuum
```

New databases keep 90 days or 5 million events, but nothing is deleted until you run retention. Vacuum gives the space back to your disk. Read what `doctor` prints, since it exits 0 even when it finds trouble.

`notifier run` shows desktop banners for new notifications. Automatic start at login only works on Linux.

## Desktop window

Start it with `logforge gui` or just `logforge`.

| Key | What it does |
|---|---|
| `Ctrl+K` | Command palette |
| `/` | Search |
| `Tab` | Next screen |
| `Up`, `Down` | Move in a list |
| `[` | Collapse the navigation |
| `a` | Acknowledge the selected alert (Alerts screen) |
| `d` | Load demo data (Overview screen) |
| `Ctrl+C` | Copy rows or search text |
| `Ctrl+E` | Export the table as CSV to a temporary folder |
| `Ctrl+Shift+E` | Export as JSON |
| `Ctrl+Shift+C` | Choose columns |
| `Ctrl+Z` | Undo a view change |
| `F1` | About and help |

Click a column header to sort. The `Alt+number` shortcuts shown beside the screen names do not work yet.

## Terminal UI

Start it with `logforge tui`, or add `--monochrome` for no colour. `q` quits, `/` searches, `Tab` and `Shift+Tab` change screen, and `j` and `k` move. On the Alerts screen `a` acknowledges and `c` closes. `t` turns a rule on or off, `r` runs a saved query and `m` marks a notification read.

## Things to know

Secret redaction is partial, and the database is not encrypted. Network sources can be added but nothing listens for them. See [SECURITY_MODEL.md](SECURITY_MODEL.md) and [KNOWN_ISSUES.md](KNOWN_ISSUES.md).
