# Command reference

Every command accepts `--db <path>` (`LOGFORGE_DB`) to choose the database file
and `--format table|json|csv` to choose the output. The list below is generated
from `src/cli/src/args.rs` by `scripts/cli-surface.py --write`; change the
argument definitions, not this file.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `2` | Rejected input: validation, query syntax, or a listener bound outside loopback |
| `3` | The requested record does not exist |
| `4` | `audit verify` found a broken hash chain |
| `5` | Storage or filesystem failure |
| `6` | A line or a file could not be parsed |

## Commands

### gui

Launch the desktop application.

```
logforge gui
```

### tui

Launch the full-screen terminal interface.

```
logforge tui [--monochrome] [--frames <frames>]
```

### source

Register, inspect, and test log sources.

```
logforge source add <name> [--kind file_batch] [--location <location>] [--glob <glob>] [--parser json_lines] [--tz UTC] [--rate-limit 50_000] [--group default]
logforge source disable <id>
logforge source enable <id>
logforge source list
logforge source remove <id>
logforge source show <id>
logforge source test <file> [--parser <parser>]
```

### ingest

Read files or directories into the event store.

```
logforge ingest dir <path> [--glob *.log] [--parser <parser>]
logforge ingest file <path> [--source <source>] [--parser <parser>] [--resume]
logforge ingest status
```

### search

Run a query against normalized events.

```
logforge search <query> [--from <from>] [--to <to>] [--tz UTC] [--limit 100]
```

### query

Save, run, and move named queries.

```
logforge query delete <name>
logforge query export <file>
logforge query import <file>
logforge query list
logforge query run <name> [--limit 100]
logforge query save <name> <query> [--description]
```

### schema

Inspect the built-in parsers and try a sample line.

```
logforge schema parser list
logforge schema parser show <name>
logforge schema parser test <line> [--parser <parser>]
```

### rule

Create, test, version, and move detection rules.

```
logforge rule add <name> [--query <query>] [--severity high] [--threshold 5] [--window 120] [--key <key>] [--description]
logforge rule disable <id>
logforge rule edit <id> [--threshold <threshold>] [--window <window>] [--severity <severity>]
logforge rule enable <id>
logforge rule export <file>
logforge rule history <id>
logforge rule import <file> [--dry-run]
logforge rule list
logforge rule test <id> [--limit 5000]
```

### alert

Work the alert queue.

```
logforge alert ack <ids>
logforge alert assign <id> [--to <to>]
logforge alert close <ids> [--reason resolved]
logforge alert link-case <alert id> [--case-id <case id>]
logforge alert list [--status <status>]
logforge alert note <id> [--text <text>]
logforge alert show <id>
```

### case

Work investigation cases, notes, tasks, and exports.

```
logforge case create <title> [--severity high] [--owner <owner>]
logforge case export <id> [--report-format markdown] [--out <out>]
logforge case list
logforge case note <id> [--text <text>]
logforge case show <id>
logforge case task <id> [--add <add>] [--complete <complete>]
```

### dashboard

Inspect and export custom dashboards.

```
logforge dashboard export <name> [--out <out>]
logforge dashboard list
logforge dashboard show <name>
```

### retention

Set and run per-group retention policies.

```
logforge retention run [--dry-run]
logforge retention set [--group default] [--max-age-days <max age days>] [--max-events <max events>] [--max-bytes <max bytes>]
logforge retention show
```

### storage

Inspect and compact the database file.

```
logforge storage check
logforge storage show
logforge storage vacuum
```

### notifier

Install and drive the background notifier.

```
logforge notifier install
logforge notifier run [--once]
logforge notifier status
logforge notifier uninstall
```

### audit

Verify the hash chain and read audit rows.

```
logforge audit show [--limit 50]
logforge audit verify
```

### config

Read, validate, and move settings.

```
logforge config export <file>
logforge config get <key>
logforge config import <file>
logforge config list
logforge config icons <cmd>
logforge config set <key> <value>
logforge config theme <choice>
```

`config icons` controls icon colour. The default is monochrome, where every
icon takes the surrounding text colour:

```
logforge config icons mode monochrome|colourful
logforge config icons set <category> <#RRGGBB>
logforge config icons reset
logforge config icons show
```

`set` switches to colourful mode, refuses a category that is not on the
navigation rail, and refuses a colour that is not `#RRGGBB`. A colour that is
too dark to read on the rail is lifted until it reaches 3 to 1 rather than
being rejected outright, so a pick is never silently thrown away.

### backup

Create and restore online database copies.

```
logforge backup create <path>
logforge backup restore <path>
```

### demo

Load or remove synthetic demo data.

```
logforge demo clear
logforge demo load
```

### doctor

Run offline health checks.

```
logforge doctor
```

### version

Print the version, operating system, and architecture.

```
logforge version
```

### completions

Write shell completion scripts.

```
logforge completions <shell>
```

### manpage

Write the manual page.

```
logforge manpage
```
