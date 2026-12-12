# Known Issues and Limitations

## Headless Linux environments

- **Desktop GUI requires X11 or Wayland:** Running `logforge gui` over SSH or on a server without an active X11 or Wayland display exits with a display initialization error. Use `logforge tui` for the full-screen terminal interface or build without desktop dependencies using `cargo build --release --package logforge-cli --no-default-features --bin logforge`.
- **Desktop notification popups need a desktop session and the platform tool:**
  `logforge notifier run` and the Notifications screen's "Send a banner" button
  shell out to `notify-send` on Linux, `osascript` on macOS and `powershell` on
  Windows, and report failure when the tool or the session is missing. On a
  headless host the banner is not delivered, and the same text is shown as a
  toast inside the GUI and stays available in the Notifications screen and
  `logforge alert list`. The Windows path passes the title and summary through
  `LOGFORGE_TITLE` and `LOGFORGE_SUMMARY` rather than splicing them into the
  script, so a hostile log field cannot become PowerShell.
- **The macOS and Windows banner paths have not been run on a real desktop.**
  CI has no display server and no notification session, so those two branches
  are compiled and their command shape is tested, but nobody has watched a
  banner appear on either system. Linux delivery is equally unproven in CI.

## Desktop GUI input controls

- **Creation forms and advanced column layout:** Creating new log sources, authoring custom JSON correlation rules, and editing multi-field retention policies are performed through the CLI (`logforge source add`, `logforge rule add`, `logforge retention set`) or configuration imports (`logforge config import`). Inside `logforge gui`, navigation, search filtering, alert acknowledgement, demo loading and undo work from the keyboard (`Ctrl+K`, `[`, `/`, `a`, `d`, `Ctrl+Z`), from the mouse, or from both; the shortcut list is in `docs/USAGE.md`.

## Single-node local storage

- **Local filesystem SQLite WAL:** LogForge-SIEM is designed for a single workstation and stores its database on a local disk. Placing the SQLite file on network-mounted filesystems (NFS, SMB/CIFS) is unsupported because shared-memory WAL locking (`-shm`) requires local POSIX or Win32 file locking semantics.
