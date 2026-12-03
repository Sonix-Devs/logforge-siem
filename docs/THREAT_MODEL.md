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

## Not covered

- A malicious operating system account with write access to the database
  file can rewrite history and recompute the hash chain. The chain detects
  accidental damage and casual edits, not an attacker who controls the file.
- The tool trusts the terminal it runs in. Escape sequences inside stored
  log fields are rendered as text, but a terminal that itself misbehaves is
  outside the model.
- Fuzzing runs on the inputs described above; it does not prove the absence
  of a crash for every possible input.
