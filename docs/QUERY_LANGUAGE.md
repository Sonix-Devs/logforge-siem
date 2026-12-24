# Query language

The same syntax is used by `logforge search`, saved queries, the search screens and detection rules.

```bash
logforge search "host:web01 AND severity:high"
logforge search "outcome:failure src_ip:10.0.0.0/8" --from -24h --limit 50
logforge search "ts>=-1h NOT user:root"
```

`--from` and `--to` take the time formats below. `--tz` sets the zone for times written without one (default `UTC`). `--limit` defaults to 100 and is capped at 10000.

A syntax error gives the byte position and a suggested fix, and exits with code 2.

**Use plain spaces.** A non-breaking space or other Unicode space in a query makes the program loop until it runs out of memory. In a rule this can stop the database from opening.

## Terms and operators

| Write | Meaning |
|---|---|
| `failed` | free text |
| `"failed password"` | a phrase |
| `fail*` | words starting with `fail` |
| `field:value` or `field=value` | equals |
| `field>value`, `>=`, `<`, `<=` | compare |
| `field:[low TO high]` | range, both ends included |
| `field:web*` | wildcard |
| `src_ip:10.0.0.0/8` | network range, IPv4 or IPv6 |
| `exists:field` | the field has a value |
| `*` or nothing | everything |

`AND`, `OR` and `NOT` must be in capitals. Lowercase `and` is searched as a word. Terms side by side are joined with `AND`, which binds tighter than `OR`. Use parentheses to group, up to 64 levels of nesting.

Inside quotes, `\"` is a quote and `\\` is a backslash. Quote values containing spaces, colons or brackets, including IPv6 addresses such as `dst_ip:"2001:db8::1"`. Timestamps like `2026-06-01T12:00:00Z` work unquoted. There is no `!=` or `IN`.

## Fields

`ts`, `host`, `user`, `src_ip`, `dst_ip`, `src_port`, `dst_port`, `action`, `outcome`, `process`, `severity`, `message`, `source_id`, `redacted`, `demo`, and `fields.<key>` for anything else the parser kept. Keys may use letters, digits and `_`. Field names are lowercase.

`message:foo` means the whole message is `foo`. To find a word inside it, search for `foo` alone or use `message:*foo*`.

Severity is one of `informational`, `low`, `medium`, `high` or `critical`. Compare it with `:` only, because `>` and `<` sort these as text.

## Times

- `now`
- relative to now, in the past: `-30s`, `-15m`, `-2h`, `-7d`, `-1w`
- RFC 3339: `2026-06-01T12:00:00Z` or with an offset
- local time: `"2026-06-01 12:00:00"` or `2026-06-01T12:00:00`

A date without a time is not accepted, and neither is `now-1h`.

## Search and rules differ

Search runs in the database. Rules check each event in memory, so a few things behave differently.

| Case | Search | Rules |
|---|---|---|
| Free text | whole words in message, host, user, IPs, action, outcome, process and extra fields | any substring of message, host, user, action or process |
| `NOT user:bob` | skips events with no user | includes them |
| Wildcards | ignore letter case | case sensitive |
| `redacted` and `demo` | `true`, `false`, `1`, `0`, `yes`, `no` | only `true` and `false` |
| `exists:` | works on any field | always true for `severity`, `message`, `source_id`, `redacted` and `demo` |
| Relative times | counted from now | counted from the event's own time |
| Local times | use `--tz` or the default zone | always UTC |

Plain `field:value` is case sensitive in both.

## Known limits of `fields.<key>` in search

Values are compared as text, so `<` and `>` give wrong answers for numbers (`50` counts as greater than `500`). A range such as `fields.http_status:[200 TO 299]` compares the message column instead of the field. Use equality, such as `fields.http_status:200`. Ports and `source_id` compare as numbers.

## Saved queries

```bash
logforge query save "ssh failures" "action:ssh_login AND outcome:failure"
logforge query run "ssh failures"
logforge query list
logforge query delete "ssh failures"
logforge query export queries.json
logforge query import queries.json
```

Saving checks the query first. Saving under an existing name replaces the query text.
