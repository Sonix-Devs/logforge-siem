<p align="center">
  <img src="assets/icon/icon-256.png" alt="LogForge-SIEM" width="96" height="96" />
</p>

# LogForge-SIEM

A local-first SIEM in one SQLite file: a desktop GUI, a terminal UI and a
scriptable CLI over the same data.

<p align="center">
  <img src="assets/brand/social-preview.png" alt="The mark beside a query for high severity events on one host" width="960" />
</p>

![Five layers stacked: front ends, service facade, pipeline, store and audit chain](docs/images/architecture.svg)
*The 13 crates and the inward dependency direction. The amber card is the boundary every front end calls.*

![One demo SSH line moving through intake, parsing, redaction, the writer, detection, the alert and the audit chain](docs/images/flow.svg)
*One `[DEMO]` SSH log line traced end to end, from the source file to Alert #1 and its audit entry.*

## Install

Download the archive for your platform from
[Releases](https://github.com/Sonix-Devs/logforge-siem/releases), check its
`.sha256` sibling, and put the binary on your `PATH`.

Linux (`x86_64`):

```bash
sha256sum --check logforge-siem-linux-x64.tar.gz.sha256
mkdir -p logforge-siem && tar -xzf logforge-siem-linux-x64.tar.gz -C logforge-siem
sudo install -m 0755 logforge-siem/logforge /usr/local/bin/logforge
```

macOS (`arm64`):

```bash
shasum -a 256 --check logforge-siem-macos-arm64.tar.gz.sha256
mkdir -p logforge-siem && tar -xzf logforge-siem-macos-arm64.tar.gz -C logforge-siem
sudo install -m 0755 logforge-siem/logforge /usr/local/bin/logforge
xattr -d com.apple.quarantine /usr/local/bin/logforge
```

Windows (`x86_64`): download `logforge-siem-windows-x64.exe`, verify the
SHA-256 that `certutil -hashfile logforge-siem-windows-x64.exe SHA256` prints,
then move it into a folder on your `PATH` as `logforge.exe`.

Every artifact also carries a build provenance attestation, which records the
workflow and commit that produced it:

```bash
gh attestation verify logforge-siem-linux-x64.tar.gz --repo Sonix-Devs/logforge-siem
```

[`docs/INSTALLATION.md`](docs/INSTALLATION.md) has the per-platform detail,
including a per-user install with no root and the desktop launcher entry.

## Quick start

You need Rust 1.89 or newer. On Linux install the window headers first:

```bash
sudo apt-get install -y build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev
git clone https://github.com/Sonix-Devs/logforge-siem.git
cd logforge-siem
make demo
make run
```

`make run-tui` opens the same database in the terminal, and `make demo` loads
synthetic `[DEMO]` rows you can search immediately.

## What it does

| Area | Capability |
|---|---|
| Ingest | Batch files, tail rotating files from a saved byte offset, watch directories, or accept loopback TCP syslog, UDP syslog and HTTP JSON lines. Every listener is off by default. |
| Parse | RFC 3164, RFC 5424, JSON lines, CEF, LEEF, Nginx and Apache combined, and key=value, with sample-based format detection. |
| Protect | Redact passwords, bearer tokens, private keys and Luhn-checked card numbers before anything reaches disk. |
| Search | Structured fields, full-text through FTS5, ranges, CIDR, relative times and boolean logic, compiled to bound SQL parameters. |
| Detect | Six rule types with window state that survives a restart, dry-run testing and rule packs. |
| Triage | Deduplicated alerts, cases with timelines and tasks, dashboards, retention policies and a hash-chained audit log. |

## Where the data lives

All state is one SQLite file in WAL mode. No network service, no account, no
telemetry.

| System | Path |
|---|---|
| Linux | `~/.local/share/logforge-siem/logforge.db` |
| macOS | `~/Library/Application Support/logforge-siem/logforge.db` |
| Windows | `%LOCALAPPDATA%\logforge-siem\logforge.db` |

Set `--db <path>` or `LOGFORGE_DB=<path>` to use another file.

## Platforms

Linux, macOS and Windows, each built and tested on GitHub Actions. The GUI
needs a desktop session; the CLI and terminal UI run on a headless server when
built with `--no-default-features`.

## Documentation

[docs/README.md](docs/README.md) indexes every page. The ones read most often:

- [Usage guide](docs/USAGE.md)
- [Command reference](docs/COMMANDS.md)
- [Configuration](docs/CONFIGURATION.md)
- [Query language](docs/QUERY_LANGUAGE.md)
- [Detection rules](docs/DETECTION_RULES.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Performance](docs/PERFORMANCE.md)
- [Known issues](docs/KNOWN_ISSUES.md)

## Building from a checkout

```bash
cargo build --release --package logforge-cli
cargo install --path src/cli
cargo install --path src/cli --no-default-features
```

The first builds the binary into `target/release`, the second installs it into
`~/.cargo/bin`, and the third leaves out the desktop GUI for a server.

## Contribute

[CONTRIBUTING.md](CONTRIBUTING.md) covers the setup, the branch model, the
commit and pull request rules, and the release process.
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) applies to every conversation.

## Security

Report a vulnerability through the private form in [SECURITY.md](SECURITY.md).
[docs/SECURITY_MODEL.md](docs/SECURITY_MODEL.md) describes the controls the
product relies on.

## Licence

MIT. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center">
  <img src="assets/brand/sonix-devs.png" alt="Sonix Devs" width="180" />
</p>
