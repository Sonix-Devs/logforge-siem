# Packaging Notes

## Linux

- Copy the `logforge` binary to `/usr/local/bin/logforge` (or `~/.local/bin/logforge` for per-user installation).
- Copy `packaging/logforge-siem.desktop` to `~/.local/share/applications/`.
- The launcher names `Icon=logforge-siem`. Install an icon under that name in
  `~/.local/share/icons/hicolor/` if your desktop should show one; none ships
  in this repository yet.

## macOS

- Extract `logforge-siem-macos-arm64.tar.gz` and place `logforge` on your `PATH`.
- An app bundle needs a `.icns` icon. None ships in this repository yet.

## Windows

- Place `logforge-siem-windows-x64.exe` (`logforge.exe`) in a user `PATH` folder.
- A shortcut or installer resource needs a `.ico` icon. None ships in this
  repository yet.
