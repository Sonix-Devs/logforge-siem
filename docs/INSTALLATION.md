# Installation

## Prebuilt binaries

Download the archive for your platform from [GitHub Releases](https://github.com/Sonix-Devs/logforge-siem/releases):

- Linux (`x86_64`): `logforge-siem-linux-x64.tar.gz`
- macOS (`arm64`): `logforge-siem-macos-arm64.tar.gz`
- Windows (`x86_64`): `logforge-siem-windows-x64.exe`

You can check the GitHub build provenance attestation with the GitHub CLI:

```bash
gh attestation verify logforge-siem-linux-x64.tar.gz --repo Sonix-Devs/logforge-siem
```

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
