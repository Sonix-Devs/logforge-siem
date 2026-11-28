# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| `0.1.x` / `dev` | Yes |

## Reporting a Vulnerability

Do not open a public GitHub issue for security vulnerabilities.

Report vulnerabilities privately through GitHub Security Advisories:

- `https://github.com/Sonix-Devs/logforge-siem/security/advisories/new`

## What to Include

- Output of `logforge version` and operating system / architecture.
- Minimal reproduction steps or hostile log/query input that triggers the issue (with real secrets removed).
- Affected crate or subsystem (`parse`, `query`, `store`, `ingest`, `detect`, `gui`, `tui`, `cli`).
- Impact assessment (for example SQL parameter bypass, redaction bypass, loopback bind bypass, or memory exhaustion).

## Response Expectations

- Initial acknowledgment on the private advisory thread within 5 business days.
- Triage and remediation plan within 14 days for confirmed vulnerabilities.
- Coordinated fix and release note publication once a patch lands on `dev`.
