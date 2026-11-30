# Usage Guide

LogForge-SIEM runs offline on your workstation with three front ends sharing one SQLite database.

## 1. Load synthetic demo data

```bash
logforge demo load
```

Every synthetic source, event, alert, and case carries `demo = true` (`[DEMO]` in tables and reports) and can be removed at any time with:

```bash
logforge demo clear
```

## 2. Ingest your own logs

```bash
# Single file (auto-detects format or accepts --parser)
logforge ingest file /var/log/auth.log --parser rfc3164 --resume

# Directory with glob pattern
logforge ingest dir /var/log/nginx --glob "*.log" --parser web_combined
```

In the desktop GUI (`logforge gui`), drag and drop any log file onto the window to ingest it immediately.

## 3. Search and pivot

```bash
logforge search "host:bastion01 AND outcome:failure" --from -24h --tz UTC --limit 50
logforge query save "Bastion Failures" "host:bastion01 AND outcome:failure"
logforge query run "Bastion Failures"
```

## 4. Triage alerts and work cases

![The alert lifecycle from fired to new, acknowledged, linked to a case and closed, with the command for each step](images/alert-states.svg)
*How one rule match becomes an alert, and which CLI command moves it to the next status.*

```bash
logforge alert list --status new
logforge alert ack 1
logforge case create "Bastion Brute Force Investigation" --severity critical --owner analyst
logforge alert link-case 1 --case-id 1
logforge case note 1 --text "Confirmed unauthorized SSH spray from 198.51.100.214"
logforge case task 1 --add "Rotate deploy SSH keys"
logforge case export 1 --report-format html --out case-1.html
```

## 5. Navigation shortcuts (GUI and TUI)

- `Ctrl+K`: Open global command palette
- `[`: Collapse or expand the left navigation rail
- `/`: Focus search query bar (TUI)
- `Alt+1` .. `Alt+0`, `Alt+N`, `Alt+A`, `Ctrl+,`, `F1`: Jump directly to screens
