# Packaging Notes

## Linux

- Copy the `logforge` binary to `/usr/local/bin/logforge` (or `~/.local/bin/logforge` for per-user installation).
- Copy `packaging/logforge-siem.desktop` to `~/.local/share/applications/`.
- Copy icons from `assets/icon/icon-*.png` and `assets/icon/logforge-siem.svg` into `~/.local/share/icons/hicolor/`.

## macOS

- Extract `logforge-siem-macos-arm64.tar.gz` and place `logforge` on your `PATH`.
- App bundle packaging uses `assets/icon/logforge-siem.icns`.

## Windows

- Place `logforge-siem-windows-x64.exe` (`logforge.exe`) in a user `PATH` folder.
- Windows shortcut / installer resources reference `assets/icon/logforge-siem.ico`.
