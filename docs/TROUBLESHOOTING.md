# Troubleshooting

## `network listener rejected: ... is not a loopback address`

Optional TCP, UDP, and HTTP listeners deliberately refuse `0.0.0.0`, `::`, or LAN interface addresses. Bind them strictly to `127.0.0.1:<port>` or `[::1]:<port>`.

## `audit chain broken at row N`

`logforge audit verify` detected an out-of-band edit, deletion, or reordering in `audit_log`. Inspect the database file's modification history and restore from your most recent verified backup (`logforge backup restore <file>`).

## `unable to initialize desktop display server`

You invoked `logforge gui` in an SSH session or headless server without X11 or Wayland. Run `logforge tui` for the full-screen terminal interface or `logforge <subcommand>` for the CLI.

## Lines appear in `malformed_events`

Run `logforge schema parser test "<sample line>"` or `logforge source test <file>` to inspect format auto-detection confidence and verify the chosen parser matches your log format.
