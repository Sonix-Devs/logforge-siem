# Installation

## Prebuilt binaries

Download the archive for your platform from [GitHub Releases](https://github.com/Sonix-Devs/logforge-siem/releases):

- Linux (`x86_64`): `logforge-siem-linux-x64.tar.gz`
- macOS (`arm64`): `logforge-siem-macos-arm64.tar.gz`
- Windows (`x86_64`): `logforge-siem-windows-x64.exe`

Each artifact ships beside a `.sha256` file. Check it before you run
anything:

```bash
sha256sum --check logforge-siem-linux-x64.tar.gz.sha256
shasum -a 256 --check logforge-siem-macos-arm64.tar.gz.sha256
certutil -hashfile logforge-siem-windows-x64.exe SHA256
```

Then check the GitHub build provenance attestation, which records the
workflow, commit and runner that produced the file:

```bash
gh attestation verify logforge-siem-linux-x64.tar.gz --repo Sonix-Devs/logforge-siem
```

### Linux

```bash
mkdir -p logforge-siem && tar -xzf logforge-siem-linux-x64.tar.gz -C logforge-siem
sudo install -m 0755 logforge-siem/logforge /usr/local/bin/logforge
logforge version
```

For a per-user install with no root, put the binary in `~/.local/bin`
instead, which is on `PATH` on most desktops:

```bash
mkdir -p ~/.local/bin
install -m 0755 logforge-siem/logforge ~/.local/bin/logforge
logforge version
```

To get a launcher entry, copy `packaging/logforge-siem.desktop` to
`~/.local/share/applications/`. The entry asks for an icon named
`logforge-siem`; the repository does not ship one, so put a matching file in
`~/.local/share/icons/hicolor/` if you want the entry to show an icon rather
than a fallback.

The GUI needs an X11 or Wayland session. On a server, `logforge tui` works over
SSH and every command works without a display.

### macOS

```bash
mkdir -p logforge-siem && tar -xzf logforge-siem-macos-arm64.tar.gz -C logforge-siem
sudo install -m 0755 logforge-siem/logforge /usr/local/bin/logforge
xattr -d com.apple.quarantine /usr/local/bin/logforge
logforge version
```

The `xattr` line clears the quarantine flag that macOS attaches to a
downloaded binary. If you would rather not run it, build from source instead;
`cargo` output is trusted locally. The archive is built for Apple silicon; on
an Intel Mac, build from source.

### Windows

The download is a single `logforge.exe`. Put it in a folder that is on your
`PATH`:

```powershell
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\logforge" | Out-Null
Move-Item .\logforge-siem-windows-x64.exe "$env:LOCALAPPDATA\logforge\logforge.exe"
[Environment]::SetEnvironmentVariable(
  "Path",
  "$env:LOCALAPPDATA\logforge;" + [Environment]::GetEnvironmentVariable("Path", "User"),
  "User"
)
logforge version
```

Open a new terminal after the `Path` change so the session picks it up.
SmartScreen may warn on first run because the binary is not signed; the
checksum and the attestation above are what to check instead.

## Building from source

### Prerequisites

- **All platforms:** Rust `1.89` or newer via [rustup](https://rustup.rs) (`rustup toolchain install stable`) and a standard C toolchain (`gcc`/`clang` on Linux, Xcode Command Line Tools on macOS, or MSVC Build Tools on Windows) for compiling the bundled SQLite + FTS5 library.
- **Linux (desktop GUI):** X11, XKB, and Wayland development packages:
  - Debian / Ubuntu:
    ```bash
    sudo apt-get update && sudo apt-get install -y pkg-config libx11-dev libxkbcommon-dev libwayland-dev
    ```
  - Fedora / RHEL:
    ```bash
    sudo dnf install -y pkgconf-pkg-config libX11-devel libxkbcommon-devel wayland-devel
    ```
  - Arch Linux:
    ```bash
    sudo pacman -S --needed pkgconf libx11 libxkbcommon wayland
    ```
- **macOS and Windows:** No extra system libraries are required for the GUI.

### Build commands

```bash
cargo build --release --package logforge-cli --bin logforge
```

Install `logforge` into `~/.cargo/bin`:

```bash
cargo install --path src/cli
```

For headless Linux servers without X11 or Wayland headers, disable the default `gui` feature:

```bash
cargo build --release --package logforge-cli --no-default-features --bin logforge
```
