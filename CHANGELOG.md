# Changelog

There is no tagged release yet. Changes are listed under Unreleased until the first one.

## Unreleased

### Added

- Log import from files and folders, with resume from the last saved position.
- Parsers for RFC 3164, RFC 5424, JSON lines, CEF, LEEF, web access logs and key=value lines, with format detection.
- Redaction of secrets and card numbers, deduplication, and enrichment from local asset, network and watchlist data.
- Storage in one SQLite file with full text search, backup, restore, retention and a hash-chained audit log.
- Six types of detection rule, a starter rule pack, rule testing and rule pack import and export.
- Alerts, suppressions, cases with notes and tasks, reports, dashboards, saved queries and notifications.
- A desktop app, a terminal UI and a command line that share the same database.
- Demo data through `logforge demo load`.
- A release workflow that builds Linux, macOS and Windows binaries with checksums and provenance.
