<p align="center">
  <img src="assets/icon/icon-256.png" alt="LogForge-SIEM icon" width="128">
</p>

<h1 align="center">LogForge-SIEM</h1>

LogForge-SIEM reads your security logs and keeps them in one SQLite file on your own machine. You can search them, run detection rules, work through alerts and cases, and export reports. It is built for analysts and small teams who do not want to run a server for this.

## Build it

There is no release yet. The version is `0.1.0-dev`, so you build from source with Rust 1.89 or newer and a C compiler.

On Debian or Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev
git clone https://github.com/Sonix-Devs/logforge-siem.git
cd logforge-siem
cargo build --release --package logforge-cli --bin logforge
```

On macOS, run `xcode-select --install` first. On Windows you need the Visual Studio Build Tools with MSVC.

If your machine has no X11 or Wayland headers, build without the desktop window:

```bash
cargo build --release --package logforge-cli --no-default-features --bin logforge
```

## Try it

```bash
./target/release/logforge demo load
./target/release/logforge search "severity:high OR severity:critical" --limit 20
```

Your data goes into `logforge.db`, in a `logforge-siem` folder inside your system's local data directory. Use `--db PATH` or `LOGFORGE_DB` to put it somewhere else.

## Three ways to use it

They all work on the same database.

| Interface | Start it with | Good for |
|---|---|---|
| Desktop app | `logforge gui`, or just `logforge` | Everyday work on Windows, macOS or Linux |
| Terminal UI | `logforge tui` | Working over SSH or without a desktop |
| Command line | `logforge <command>` | Scripts, with `table`, `json` or `csv` output |

Every command is listed in [docs/COMMANDS.md](docs/COMMANDS.md). The rest of the documentation starts at the [docs index](docs/README.md).

## Contributing and license

Want to help? Read [CONTRIBUTING.md](CONTRIBUTING.md).

LogForge-SIEM is under the [MIT license](LICENSE). Licenses for the bundled crates and the Inter and JetBrains Mono fonts are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
