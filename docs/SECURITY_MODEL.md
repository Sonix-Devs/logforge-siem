# Security model

LogForge-SIEM is a single-user tool that runs on your own workstation. It has no login, user accounts or roles. Anyone who can read or write the database file can read or change everything in it, so your operating system account and file permissions are the real access control.

The database is a plain SQLite file and is not encrypted. The `-wal` file next to it is just as readable. If the logs are sensitive, use an encrypted disk and keep the database off shared folders.

## What it protects and from whom

The main things worth protecting are secrets that slipped into log lines, the stored events, alerts and cases, the audit history, and the program staying responsive. The likely attacker is whoever can get text into a log that you later open. Other accounts on the same machine matter too, as far as file permissions allow them in. Someone with administrator rights, or write access to the database, is outside what this tool can defend against.

## Network

The program does not upload logs or send telemetry. The command line, terminal UI and desktop window read files and query the local database. None of them opens a network port, even if you add a `tcp_syslog`, `udp_syslog` or `http_jsonl` source and enable it.

The code library does contain TCP, UDP and HTTP listeners. They refuse any address that is not loopback, and the settings check applies the same rule even to disabled listeners. If another program uses them, know that they have no authentication or TLS, so any process on the machine can send them events. The `network_listeners_active` value in `doctor` only reflects the settings, not open ports.

The only programs started while running are the desktop notification tools: `notify-send`, `osascript` or `powershell`.

## Hostile log lines

Parsers return an error for a line they cannot read, and the line goes to a separate table of malformed events. Long lines are cut to 16 KiB by default before parsing. The cut happens after the whole line has been read, and a file is read fully into memory before it is stored. A huge file, or one enormous line, can use a lot of memory.

## Hostile queries

Values you type are passed to SQLite as bound parameters, and field names come from a fixed list, so a query cannot inject SQL. Parentheses and `NOT` can nest 64 levels. A very long flat list of words has no such limit.

A query containing a non-breaking space or another non-ASCII space hangs the program. See [KNOWN_ISSUES.md](KNOWN_ISSUES.md).

## Secret redaction

Before storing an event, the program looks for four things: `password=`, `secret=` and API key assignments (with `=` or `:`), `Bearer` tokens of 12 characters or more, PEM private key blocks, and card numbers that pass the Luhn check. It also blanks top-level fields named like `password`, `token` or `private_key`.

Treat this as a safety net with holes. An event marked redacted can still hold the secret elsewhere:

* JSON written as `"password": "..."` stays in the raw line, and often in the message and search index too.
* Malformed lines only get the pattern check.
* Nested JSON, and columns such as host or action, are not checked.
* Patterns you import with `config import` are not saved, so later runs use the built-in four.

Remove real credentials before you ingest logs if it matters.

## Text shown in your terminal

Control characters in log text are printed as they are in the terminal UI and in table or CSV output. A crafted line could move your cursor or clear the screen. Use `--format json` for logs you do not trust, because JSON escapes these characters.

Markdown case exports do not escape HTML tags from log messages. Be careful where you render them.

## Audit history

Changes such as settings, rules, ingests, alert actions, cases, backups and retention are written to an audit log. Each row carries a SHA-256 hash of its contents and of the row before it. `logforge audit verify` checks the chain and exits with code 4 if it is broken. `doctor` reports the same result but still exits 0.

The chain catches edits and gaps. It does not catch:

* removal of the newest rows;
* someone who edits rows and recalculates every later hash, since there is no secret key;
* edits to events, alerts or cases, which the chain does not cover.

Not everything is logged. Searches, exports, events arriving through the library queue, automatic alerts and marking notifications read leave no audit row. The row is also written separately from the change itself, so a crash between the two can lose it. Restoring a backup replaces the audit log with the one in the backup.

If you need the history as evidence, keep copies on another machine.

## Reporting a problem

Report vulnerabilities privately, as described in [SECURITY.md](../SECURITY.md).
