# Threat Analysis

## Assets protected

- Sensitive credentials or cardholder numbers accidentally logged by applications.
- Integrity of stored security events, detection rules, alerts, cases, and the `audit_log` chain.
- Availability and bounded memory usage of the analyst's workstation when processing untrusted or adversarial log files.

## Trust boundaries and mitigations

| Threat | Boundary | Mitigation |
|---|---|---|
| Log injection / parser crash via binary or gigabyte lines | File / loopback intake | `truncate_utf8` enforces `raw_line_limit_bytes`; zero `unwrap` in parsers; fuzz tests cover all 7 parsers |
| Memory exhaustion from log floods | Reader -> writer | Fixed-capacity `sync_channel` with explicit `block_reader` or `drop_newest` backpressure |
| SQL injection via crafted log fields or analyst search queries | Query compiler -> SQLite | Bound parameters (`?`) only; FTS5 terms quoted as phrase literals |
| Accidental network exposure of log listener | Loopback socket bind | `validate_loopback_bind` rejects any non-loopback `IpAddr` |
| Secret leakage into FTS5 index or case reports | Parser -> SQLite / exports | `Redactor` runs prior to DB write and FTS5 trigger indexing |
| Silent tampering with audit history | Local SQLite file | Contiguous ID + SHA-256 `prev_hash`/`row_hash` chain checked by `audit verify` |
| A hostile analyst query that crashes or hangs the interface | Query text box -> lexer, parser, compiler | Fuzz target `query_parser`; deterministic test drives every seed with a glyph inserted at every position, nesting to 4096 levels, and 64 KiB tokens |
| A query that nests deep enough to exhaust the stack | Query text box -> recursive descent parser | The parser refuses a group or a NOT that nests beyond 64 levels with a syntax error that names the limit, so a wall of parentheses or NOTs is a message and not an abort |
| A hostile line that crashes a parser | File / loopback intake | Fuzz target `event_line_parsers` runs all seven parsers over the same bytes; the deterministic test adds every ASCII control character and the bidi override characters |
| A redaction pattern that hangs ingest | Admin bundle -> regex engine | At most 64 patterns, 4 KiB per pattern text, and the engine's 4 MiB compiled size limit; the default redactor never calls `expect` |

## What this round changed

The redaction pattern list comes from the operator through the admin
bundle, and it used to be compiled with no bounds. A short pattern with
nested repetition costs the regex engine a long time on a single line, and
every ingested line is tested against every pattern, so one bad pattern was
a denial of service on ingest. Compilation now refuses more than 64
patterns, a pattern longer than 4 KiB, or a program larger than the
engine's 4 MiB size limit, and each refusal names the pattern. A pattern
that fails to compile already surfaced at admin time; it can no longer take
the process down through `Default`, which now falls back to the builtin
rules instead of calling `expect`.

## Round-five audit: the hunt, unit by unit

Each crate was read looking for a way in, not for a bug in the happy path.

| Unit | What was looked for | Result |
|---|---|---|
| `core` | Deserialising a hostile config or settings bundle | `icons.overrides` is the only new operator-supplied structure. It now validates the category against a fixed list and the colour against six hex digits before it is stored, and a bad entry is rejected with the field named. Bounded at one entry per category because the map is keyed by category. |
| `store` | SQL injection, unbounded reads, silent coercion | Every value is bound. `LIMIT` is never formatted into SQL. One finding, below. |
| `service` | A caller reaching storage without validation | `update_config` calls `AppConfig::validate` before it writes, so the icon validation holds for the CLI, the TUI and the GUI alike. |
| `query` | Parser panic, stack exhaustion | One `expect` in the bracket branch, guarded by the `peek` in the same condition. The nesting limit is already covered. No change. |
| `ingest` | Unbounded line, offset arithmetic | Line length is enforced by `truncate_utf8`; the offset is carried in the reader result and compared, not recomputed. No change. |
| `detect` | A rule that loops or allocates without bound | Covered by the existing rule-count and regex-size limits. No change. |
| `redact` | A pattern that backtracks forever | Compiled under the 4 MiB program limit with a 64-pattern and 4 KiB-text ceiling. No change. |
| `report` | Export path traversal | The path is operator-supplied, not log-supplied. Out of scope, and said so below. |
| `ui` / `gui` / `tui` | A stored field rendered as an escape sequence | Stored text is drawn through the bitmap font, so a stored `\x1b` is glyphs and not a terminal command. The one place raw text reaches a terminal is the TUI, which paints cell by cell. No change. |
| `cli` | Argument that becomes a path or a shell | No shell is invoked anywhere; `std::fs` takes the path directly. `config icons set` validates before it saves. |

### Finding: a timestamp that is not a timestamp reads as 1970

`parse_ts_utc` in `store` falls back to the Unix epoch when an RFC 3339
column does not parse. Nothing an operator types reaches it, and SQLite only
holds what the store wrote, so the only ways to hit it are a hand-edited
database or a downgrade from a future schema. The effect is a plausible-looking
1970 date rather than an error, which hides the damage instead of showing it.

It is not fixed here. Making the twelve call sites fallible is a mechanical
change across the read paths of alerts, cases, events, audit and sources, and
it would turn a corrupt row from "wrong date" into "the list does not load at
all", which is a worse trade without a repair command beside it. The honest
sequence is: add `logforge doctor --repair` that reports and rewrites a bad
timestamp, then make the readers fallible once there is a way back. Recorded
here so the decision is visible rather than accidental.

## Not covered

- A malicious operating system account with write access to the database
  file can rewrite history and recompute the hash chain. The chain detects
  accidental damage and casual edits, not an attacker who controls the file.
- The tool trusts the terminal it runs in. Escape sequences inside stored
  log fields are rendered as text, but a terminal that itself misbehaves is
  outside the model.
- Fuzzing runs on the inputs described above; it does not prove the absence
  of a crash for every possible input.
