# Detection rules

A rule watches new events and raises an alert when its condition is met. Conditions are written in the [query language](QUERY_LANGUAGE.md). Duplicate events do not count, and time windows use the event's own timestamp.

## Adding and editing

```bash
logforge rule add "Sudo failures" --query "process:sudo AND outcome:failure" --key user
logforge rule edit 3 --threshold 10 --window 300 --severity critical
logforge rule list
logforge rule test 3
logforge rule disable 3
logforge rule enable 3
logforge rule history 3
```

`rule add` creates a threshold rule. Defaults are severity `high`, threshold 5, window 120 seconds and suppression 300 seconds. `--query` is required, and `--key` groups the count by a field. `--description` adds a note.

`rule edit` cannot change the query. On other rule types it changes only the severity. There is no delete command, so disable rules you don't want.

`rule test` replays the newest 5000 events (up to 50000 with `--limit`) and reports what would have fired, without creating alerts.

**Check your query before `rule add`.** The rule is saved before the query is checked. A bad query then stops almost every command, and both interfaces, from opening the database. Try it first with `logforge search "<query>" --limit 1`, or import with `--dry-run`. Recovery steps are in [troubleshooting](TROUBLESHOOTING.md). Never put a non-breaking space in a query, as it makes the program loop until it runs out of memory.

## Rule types

| Type | Fires when | Settings |
|---|---|---|
| `threshold` | enough matches arrive in a window | `query`, `group_key`, `threshold`, `window_seconds` |
| `sequence` | steps match in order | `steps` (at least 2), `group_key`, `window_seconds` |
| `rate_change` | the recent rate jumps above the usual one | `query`, `group_key`, `factor`, `short_window_seconds`, `baseline_window_seconds`, `min_events` |
| `first_seen` | a new value appears | `query`, `value_field`, `scope_field` |
| `absence` | a known key goes quiet | `query`, `group_key`, `max_silence_seconds` |
| `distinct_count` | one key touches many different values | `query`, `group_key`, `distinct_field`, `threshold`, `window_seconds` |

`group_key` is optional for `threshold` and `rate_change`, and so is `scope_field`. Without it all events count together. A named field that is missing groups under `(missing)`. The other rule types skip events that lack the field.

After firing for a key, `threshold` and `distinct_count` wait one window before firing again for it, and `rate_change` waits one short window.

In a sequence, a repeat of the first step restarts the count from that event. Other events in between are ignored. `first_seen` learns the first value for each scope silently.

`absence` rules never fire in the shipped apps, because nothing runs the check on a timer.

## Rule packs

Other rule types, and query changes, go through JSON files.

```bash
logforge rule export rules.json
logforge rule import rules.json --dry-run
logforge rule import rules.json
```

A pack has `pack_name`, `version` and `rules`. See `examples/rules/sample_pack.json` for a full rule. The `logic` object is where the type goes:

```json
{"kind": "sequence", "steps": ["outcome:failure", "outcome:success"], "group_key": "src_ip", "window_seconds": 600}
```

Rules are matched by name. An existing name is overwritten, including its enabled state, and gets a new version number. Rules missing from the file are left alone. The dry run lists added and changed rules, but compares only logic, severity and description.

The import checks query grammar and field names, but not values. A bad port or time in a rule simply never matches.

## Starter rules

A database with no rules gets these eight.

| Name | Type | Fires on | Severity |
|---|---|---|---|
| SSH Brute Force by Source IP | threshold | 5 failed SSH logins per source IP in 120 s | high |
| SSH Failure Followed by Success | sequence | failure then success from one IP in 600 s | critical |
| Windows Account Logon Failure Burst | threshold | 5 failed logons per user in 180 s | high |
| Web Path Traversal Probe | threshold | one request with `../` in the path | high |
| Web Scanner 404 Burst | threshold | 8 responses with 404 per IP in 60 s | medium |
| Firewall Deny Spike | threshold | 10 denies per IP in 120 s | medium |
| Privilege Escalation Command | threshold | one sudo or privilege event | high |
| Lateral Movement Multi-Host User | distinct count | one user succeeding on 3 hosts in 600 s | critical |

Each carries MITRE ATT&CK technique IDs, which the terminal UI counts as coverage for enabled rules.

## From a match to an alert

A match is first checked against suppressions. A suppression silences one key, for one rule or all, until it expires. No command or screen creates them yet.

If an alert for the same rule and key was last seen within the rule's suppression time and is not closed, the match is added to it and the hit count goes up. Acknowledged alerts and alerts linked to a case still collect hits. Otherwise a new alert is created.

A new alert also creates a notification, unless it is quiet hours, the severity is informational, or one for the same rule and key was sent in the last 300 seconds. Notification text holds the rule name and key, never the log message.

Rules see events after [redaction](SECURITY_MODEL.md). Their window state is saved in the database, so it survives a restart.
