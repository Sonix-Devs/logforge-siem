# Installation

## Prebuilt binaries

Download the archive for your platform from GitHub Releases and verify its build provenance attestation with `gh attestation verify`:

```bash
gh attestation verify logforge-siem-linux-x64.tar.gz --repo Sonix-Devs/logforge-siem
```

## Building from source

### Prerequisites

- Rust `1.89+` (`stable`)
- C compiler (`gcc`, `clang`, or MSVC) for compiling the bundled SQLite + FTS5 amalgamation
- On Linux when building with the default `gui` feature: `pkg-config`, `libx11-dev`, `libxkbcommon-dev`, `libwayland-dev`

### Commands

```bash
# Full build (GUI + TUI + CLI)
cargo build --release --package logforge-cli --bin logforge

# Headless build (TUI + CLI only, zero display server libraries)
cargo build --release --package logforge-cli --no-default-features --bin logforge
```

## Platform verification status

CI builds and executes unit, acceptance, and smoke tests on:
- Ubuntu Linux (`ubuntu-latest`)
- Windows (`windows-latest`)
- macOS (`macos-latest`)

Interactive live desktop window rendering (`logforge gui`) and OS desktop notification popups cannot open a physical display on headless CI runners; see `docs/KNOWN_ISSUES.md` and `docs/QUALITY.md` for live verification status.
