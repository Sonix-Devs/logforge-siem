# Installation

Everything is in one program, `logforge`. Version 0.1.0-dev has no published release yet, so build it from source.

## What you need

Rust 1.89 or newer, installed with `rustup`, and a C compiler for the bundled SQLite.

* Debian or Ubuntu: `sudo apt-get install -y build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev`
* Fedora: `sudo dnf install -y gcc make pkgconf-pkg-config libX11-devel libxkbcommon-devel wayland-devel`
* Arch: `sudo pacman -S --needed base-devel pkgconf libx11 libxkbcommon wayland`
* macOS: `xcode-select --install`
* Windows: Visual Studio 2022 Build Tools with "Desktop development with C++"

## Build and run

```bash
git clone https://github.com/Sonix-Devs/logforge-siem.git
cd logforge-siem
cargo build --release --package logforge-cli --bin logforge
./target/release/logforge --db local.db demo load
./target/release/logforge --db local.db tui
```

To install it for your user:

```bash
cargo install --path src/cli
```

On a server without a display, add `--no-default-features`. You keep the command line and terminal UI and lose the desktop window. In that build, run `logforge tui` or a command, because bare `logforge` tries to open the window and fails.

## Release files

When maintainers publish a release, it has one file for each of these:

| System | File |
|---|---|
| Linux x86_64 | `logforge-siem-<version>-linux-x86_64.tar.gz` |
| macOS on Apple silicon | `logforge-siem-<version>-macos-aarch64.tar.gz` |
| Windows x86_64 | `logforge-siem-<version>-windows-x86_64.exe` |

Intel Macs need to build from source. The macOS and Windows files are not code signed, so your system may warn you.

Each file has a matching `.sha256`. Check it before running anything:

```bash
sha256sum --check logforge-siem-<version>-linux-x86_64.tar.gz.sha256
gh attestation verify logforge-siem-<version>-linux-x86_64.tar.gz --repo Sonix-Devs/logforge-siem
```

On macOS use `shasum -a 256 --check`. On Windows compare the output of `certutil -hashfile <file> SHA256` with the value in the `.sha256` file. The second command above is optional and needs the GitHub CLI.

### Linux

```bash
mkdir logforge
tar -xzf logforge-siem-<version>-linux-x86_64.tar.gz -C logforge
install -Dm755 logforge/logforge ~/.local/bin/logforge
```

Make sure `~/.local/bin` is on your `PATH`. The archive also has a menu entry and icons under `share/`, which you can copy to `~/.local/share/`.

### macOS

```bash
tar -xzf logforge-siem-<version>-macos-aarch64.tar.gz
xattr -dr com.apple.quarantine LogForge-SIEM.app
./LogForge-SIEM.app/Contents/MacOS/logforge version
```

### Windows

Rename the `.exe` to `logforge.exe`, put it in a folder such as `%LOCALAPPDATA%\logforge`, and add that folder to your `Path`.

## Where your data goes

By default the database is `logforge.db` in a `logforge-siem` folder inside your local application data directory. Use `--db` or `LOGFORGE_DB` to put it somewhere else. It is not encrypted.

If something goes wrong, see [TROUBLESHOOTING.md](TROUBLESHOOTING.md).
