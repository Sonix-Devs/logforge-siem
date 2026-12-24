# Known issues and limitations

These are the bugs and gaps in version 0.1.0-dev, with a way around each where there is one.

## Bugs that can bite

**Non-ASCII spaces freeze queries.** A non-breaking space or em space in a search, saved query or rule makes the program loop and use more and more memory. In the desktop window or terminal UI it freezes everything. Text pasted from a word processor is the usual source. Kill the process and retype the spaces. Log files are not affected.

**A bad `rule add` can lock you out.** The rule is saved before its query is checked. After that, nearly every command fails on startup, and `rule edit` cannot change the query. No audit row is written for the saved rule. Test the query with `search` first. The fix is in [TROUBLESHOOTING.md](TROUBLESHOOTING.md).

**Redaction misses secrets.** JSON `"password": "..."` and `"token": "..."` can stay in the raw line, message and search index. Malformed lines, nested JSON and columns such as host or action are only partly checked or not at all. Text added from asset and watchlist records is not checked. Imported custom patterns are lost when the process exits.

**Control characters reach your terminal.** The terminal UI and table or CSV output print them as stored. Use `--format json` for untrusted logs.

**Ranges on custom fields search the message.** `fields.http_status:[200 TO 299]` compares the message text instead of the field.

**Severity comparisons are alphabetical.** `severity>=high` leaves out `critical`. Write `severity:high OR severity:critical`.

**Relative times in rules do not work as expected.** A rule compares `ts>=-15m` against the event's own time, so it is always true.

**Bad timestamps in key=value lines are ignored.** The event is stored with the time of the ingest and is not reported as malformed. Bad port numbers are dropped silently.

## Searches and rules disagree

A bare word in a search uses the full text index over nine columns. The same word in a rule is a substring check on message, host, user, action and process. `NOT user:bob` skips events without a user in a search, but matches them in a rule.

## Detection

* `rule add` only makes threshold rules. Other kinds come from JSON packs through `rule import`.
* Absence rules never fire, because no front end runs the check. They also cannot notice a source that has never been seen.
* There is no command to add or remove suppressions.
* `rule add` ignores your configured default window and suppression time. It uses 120 and 300 seconds.
* A dry run of `rule import` can say "unchanged" when tags, techniques, enabled state or suppression time will be overwritten.
* Every import raises the version of each existing rule, even if nothing changed.
* "First seen" rules remember values forever. Events dated far in the future can also pile up in rule memory.

## Sources and ingest

* Network and directory-watch sources do nothing by themselves. No listener or watcher runs.
* `--resume` reads once from the saved position and exits.
* The source rate limit is stored and never applied.
* A file is held in memory while it is ingested, and a line is read whole before being cut.
* Dropping a large file on the desktop window freezes it until the ingest finishes.
* There are no commands for field mappings, asset import or watchlists, or for listing malformed lines.
* Private IPv4 addresses are always tagged `internal`.

## Desktop window

* The `Alt+number` and `Ctrl+,` shortcuts shown in the navigation do nothing.
* Only the search box, settings filter and About search accept typing. Use the command line to create sources, rules, notes and cases.
* Following the system theme always gives the light theme. Compact density, text scale and log level have no effect.
* The navigation rail does not collapse by itself when you narrow the window.
* The GitHub link dialog cannot be opened from any button.

## Terminal UI

Wide characters such as Chinese or Japanese push lines past the screen edge. `COLORTERM` is only recognised in lower case. The retention key only does a dry run.

## Storage and audit

* Retention never runs on a timer. Run `retention run` yourself. It does not remove malformed lines, alerts or cases.
* `retention set` clears any limit you leave out.
* A backup does not contain the audit row that records it. A restore drops audit rows written since the backup, and the in-memory queue keeps its old settings.
* Two processes writing at once can collide on an audit row and fail.
* The audit chain cannot detect removal of the newest rows or a full recalculation of hashes.
* The database is not encrypted.

## Command line output

`query run` prints only a match count in table and CSV form. Several other commands also give a one-line summary as CSV. Use `--format json`, or `search` with `--format csv` for event rows.

`doctor` and `storage check` exit 0 even when they report damage.

## Notifications and demo data

`notifier run` marks notifications read even if the desktop banner failed. It handles 200 per pass.

`notifier install` only produces a working autostart entry on Linux. On macOS and Windows it writes the Linux format to places the system does not run.

`demo clear` leaves behind the two demo saved queries, the demo dashboard, demo notifications, colour assignments and rule state. Use a scratch database if you want it all gone.

## Building and testing

`Cargo.lock` is not committed, so builds can pick up newer dependencies. Tests do not show a real desktop banner on any platform. The benchmark memory figures come from a tiny demo database, and desktop memory is not measured. See [PERFORMANCE.md](PERFORMANCE.md).
