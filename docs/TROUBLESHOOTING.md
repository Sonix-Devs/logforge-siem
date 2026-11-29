# Troubleshooting

## Linux build fails with `pkg-config` or missing `x11` / `xkbcommon` / `wayland` headers

Building the default desktop GUI on Linux requires the X11, XKB, and Wayland development packages:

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

If you are on a headless server and only want the CLI and terminal UI, build or install with `--no-default-features`:

```bash
cargo install --path src/cli --no-default-features
```

## Build fails with `linker 'cc' not found` or missing MSVC `link.exe`

The bundled SQLite + FTS5 library compiles C code during `cargo build`:

- Linux (Debian/Ubuntu): `sudo apt-get install -y build-essential`
- macOS: `xcode-select --install`
- Windows: Install **Desktop development with C++** in Visual Studio Build Tools.

## `logforge: command not found` after `cargo install --path src/cli`

Add Cargo's binary directory to your shell `PATH`:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

On Windows PowerShell, `%USERPROFILE%\.cargo\bin` is added by `rustup`; open a new terminal window after installation so the updated `PATH` takes effect.

## `make run` or `logforge gui` fails on SSH, WSL, or a headless server

`logforge gui` requires an active X11, Wayland, macOS, or Windows desktop session. Over SSH or on a headless machine, launch the full-screen terminal UI instead:

```bash
make run-tui
```

or run `logforge tui`.

## macOS Gatekeeper blocks the downloaded binary

After extracting `logforge-siem-macos-arm64.tar.gz`, clear the quarantine attribute before running `./logforge`:

```bash
xattr -d com.apple.quarantine ./logforge
```

## `database is locked` or I/O error on a network drive

SQLite WAL mode (`-wal` and `-shm` files) requires local filesystem locking. Store the database on a local disk rather than NFS or SMB/CIFS shares, and pass `--db /local/path/logforge.db` (or set `LOGFORGE_DB`) if your home directory is network-mounted.

## `network listener rejected: ... is not a loopback address`

Optional TCP, UDP, and HTTP listeners refuse `0.0.0.0`, `::`, or LAN interface addresses. Bind them strictly to `127.0.0.1:<port>` or `[::1]:<port>`.

## `audit chain broken at row N`

`logforge audit verify` detected an out-of-band edit, deletion, or reordering in `audit_log`. Inspect the database file's modification history and restore from your most recent backup (`logforge backup restore <file>`).

## Lines appear in `malformed_events`

Run `logforge schema parser test "<sample line>"` or `logforge source test <file>` to inspect format auto-detection confidence and confirm the selected parser matches your log format.
