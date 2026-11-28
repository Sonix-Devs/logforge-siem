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
| SQL injection via crafted log fields or analyst search queries | Query compiler -> SQLite | Bound parameters (`?`) only; FTS5 terms quoted as phrase literals; verified by `ac10` |
| Accidental network exposure of log listener | Loopback socket bind | `validate_loopback_bind` rejects any non-loopback `IpAddr` |
| Secret leakage into FTS5 index or case reports | Parser -> SQLite / exports | `Redactor` runs prior to DB write and FTS5 trigger indexing; verified by `ac04` |
| Silent tampering with audit history | Local SQLite file | Contiguous ID + SHA-256 `prev_hash`/`row_hash` chain verified by `audit verify` (`ac08`) |
