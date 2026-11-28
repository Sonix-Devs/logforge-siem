# Security Architecture

1. **Offline by default:** LogForge-SIEM makes zero outbound network connections. GitHub links on the About screen require explicit user confirmation displaying the full URL and diagnostic preview before anything is opened.
2. **Loopback-only listeners:** Optional TCP syslog, UDP syslog, and HTTP JSON lines listeners default to disabled and enforce `IpAddr::is_loopback()` (`127.0.0.1` / `::1`) before socket binding.
3. **Pre-storage secret redaction:** Passwords, API keys, Bearer tokens, PEM private keys, and Luhn-validated payment card numbers are scrubbed in `logforge-parse` before insertion into `events`, `events_fts`, or `malformed_events`. Original secret text is never stored.
4. **Parameterized SQL everywhere:** `logforge-query` never interpolates user strings into SQL syntax; every value is bound via `rusqlite` parameters.
5. **Tamper-evident audit trail:** Every state-changing service call appends a SHA-256 chained record to `audit_log` verified by `logforge audit verify`.
6. **Least-privilege notifications:** `logforge notifier` installs per-user autostart files without administrator rights and strips raw event payloads from notification banners.
