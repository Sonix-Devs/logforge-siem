# Known Issues and Limitations

## Headless Linux environments

- **Desktop GUI requires X11 or Wayland:** Running `logforge gui` over SSH or on a server without an active X11 or Wayland display exits with a display initialization error. Use `logforge tui` for the full-screen terminal interface or build without desktop dependencies using `cargo build --release --package logforge-cli --no-default-features --bin logforge`.
- **Desktop notification popups require a notification session:** `logforge notifier run` delivers native banners through `notify-send` on Linux, Notification Center on macOS, and PowerShell notifications on Windows. On headless hosts without an active desktop session, alerts remain accessible in the in-app Notifications screen and via `logforge alert list`.

## Desktop GUI input controls

- **Creation forms and advanced column layout:** Creating new log sources, authoring custom JSON correlation rules, and editing multi-field retention policies are performed through the CLI (`logforge source add`, `logforge rule add`, `logforge retention set`) or configuration imports (`logforge config import`). Inside `logforge gui`, navigation, search filtering, alert acknowledgement, demo loading, and undo actions operate via keyboard shortcuts (`Ctrl+K`, `[`, `/`, `a`, `d`, `z`) and left-click selection.

## Single-node local storage

- **Local filesystem SQLite WAL:** LogForge-SIEM is designed for a single workstation and stores its database on a local disk. Placing the SQLite file on network-mounted filesystems (NFS, SMB/CIFS) is unsupported because shared-memory WAL locking (`-shm`) requires local POSIX or Win32 file locking semantics.
