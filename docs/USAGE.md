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

## 5. Navigation shortcuts

The list below is what the desktop window binds. The terminal interface has
its own keys, listed after it.

- `Ctrl+K`: Open the global command palette, which filters on the screen name and its id
- `[`: Collapse or expand the left navigation rail
- `/`: Focus the search query bar and type into it; `Enter` runs the query, `Esc` leaves
- `Esc`: Leave whichever field has focus
- `Ctrl+Z`: Undo the last navigation, query or column sort
- `Ctrl+C`: Copy the focused field, or the selected table rows when no field has focus
- `Ctrl+E`: Export the visible view to a CSV in the temporary directory
- `Ctrl+Shift+E`: Export the visible view to JSON
- `Ctrl+Shift+C`: Open and close the column chooser
- `Alt+Left`, `Alt+Right`: Move the sorted column one place; `Ctrl+Z` puts it back
- `F1`: Jump to the About screen
- `a`: Acknowledge the selected alert on the Alerts screen
- `d`: Load the demo data from the Overview screen

Clicking a column header sorts by that column and a second click flips the
direction; the press that lands on the trailing edge resizes instead. The
Settings filter and the About guide search are ordinary fields: click one and
type.

### Terminal interface

- `q`: Quit
- `Ctrl+K`: Open the command palette
- `[`: Collapse or expand the left navigation rail
- `/`: Focus the search query bar
- `Tab`, `Shift+Tab` or `J`, `K`: Move between screens
- `j`, `k` or the arrow keys: Move between rows
- `a`, `c`: Acknowledge or close the selected alert on the Alerts screen
- `d`: Load the demo data on the Overview screen
- `m`: Mark the selected notification read on the Notifications screen
- `I`: Switch icon colours between monochrome and colourful
