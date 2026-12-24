# Third-Party Notices

LogForge-SIEM itself is licensed under MIT (`LICENSE`, copyright 2026 Sonix Devs). It builds on Rust crates from crates.io and embeds two open-source typeface families.

## Rust crates

Versions are set in `[workspace.dependencies]` in `Cargo.toml` (`rusqlite` with `bundled` SQLite and `backup`, `winit`, `softbuffer`, `crossterm`, etc.). The crate list below lists direct workspace dependencies; their transitive dependencies (for example `libsqlite3-sys` for the bundled SQLite C source) are checked in CI by `cargo deny` against `deny.toml`.

| Crate(s) | Licence | What it is used for |
|---|---|---|
| `rusqlite` (`libsqlite3-sys` bundled SQLite) | MIT (`rusqlite`, `libsqlite3-sys`); SQLite itself is public domain | Embedded SQLite with FTS5 and online backup API (`src/store`, and in `src/cli` dev tests only) |
| `serde`, `serde_json`, `thiserror` | MIT OR Apache-2.0 | Data types, JSON config and rule packs, typed errors |
| `chrono`, `chrono-tz` | MIT OR Apache-2.0 | UTC timestamps, timezones, IANA timezone tables |
| `clap`, `clap_complete`, `clap_mangen` | MIT OR Apache-2.0 | Command parsing with `env` support, shell completions, ROFF manpage output |
| `regex` | MIT OR Apache-2.0 | Secret redaction patterns |
| `sha2`, `hex` | MIT OR Apache-2.0 | SHA-256 deduplication hash in `src/parse` and audit chain hashes in `src/store` (`hex` encoding there too); `sha2` also in `src/ui` |
| `crossterm` | MIT | Terminal input events, raw mode, cursor control, and colours in `src/tui` |
| `winit` | Apache-2.0 | Desktop window and input events (feature `desktop-window` in `logforge-gui`) |
| `softbuffer` | MIT OR Apache-2.0 | Presenting CPU-drawn pixel buffers to the window (feature `desktop-window` in `logforge-gui`) |
| `png` | MIT OR Apache-2.0 | Decoding window icons in `src/gui/src/window.rs` and encoding gallery PNGs in `src/ui/src/bin/ui_gallery.rs` |
| `csv` | Unlicense OR MIT | Asset CSV import in `src/service/src/admin.rs` and CSV output in `src/report` and `src/cli/src/output.rs` |
| `ipnet` | MIT OR Apache-2.0 | IPv4 and IPv6 CIDR parsing and containment in `src/parse` (enrichment), `src/query` and `src/store` |
| `rand`, `rand_chacha` | MIT OR Apache-2.0 | Seeded ChaCha8 demo generator in `src/service` and seeded test corpora |
| `ab_glyph` | Apache-2.0 | TrueType outline metrics and rasterisation for `Canvas` text |
| `arboard` | MIT OR Apache-2.0 | System clipboard copy, cut, and paste (feature `desktop-window` in `logforge-gui`) |
| `dirs` | MIT OR Apache-2.0 | Local data directory path for the default database file (`src/core`) and per-user autostart paths (`src/notify`) |
| `glob` | MIT OR Apache-2.0 | Pattern matching for directory ingest paths in `src/ingest` |
| `tempfile` | MIT OR Apache-2.0 (used in tests and benchmarks only) | Temporary directories and files in tests and `benches/pipeline_bench.rs` |
| `criterion` | Apache-2.0 (benchmark harness in `src/cli` dev-dependencies) | Harness for `benches/pipeline_bench.rs` |

`deny.toml` checks three targets (`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`) with `all-features = true`, denies crates.io outside `crates.io-index` and denies git sources, and allows `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `ISC`, `Unicode-3.0`, `Zlib`, `BSL-1.0`, `MPL-2.0`, `Unlicense`, `0BSD`, and `NCSA`. It ignores two RustSec informational notices (`RUSTSEC-2026-0543` for `chrono` and `RUSTSEC-2026-0555` for `chrono-tz`) whose advisories are unmaintained-crate notices rather than vulnerabilities; the reasons are written in `deny.toml`.

## Embedded typefaces

Both typefaces are stored as static `.ttf` files in `src/ui/assets/fonts/` and embedded into the binary with `include_bytes!` in `src/ui/src/text.rs`. Their full SIL Open Font License 1.1 texts sit beside them.

| Typeface | Files in `src/ui/assets/fonts/` | Licence file | Copyright holder |
|---|---|---|---|
| Inter (`Family::Ui` text rendering) | `InterTight-Regular.ttf`, `InterTight-Medium.ttf`, `InterTight-Semibold.ttf`, `InterTight-Bold.ttf` (embedded name table family: `Inter Variable`) | `Inter-OFL.txt` | The Inter Project Authors |
| JetBrains Mono (Regular, Medium, Bold for `Family::Mono`) | `JetBrainsMono-Regular.ttf`, `JetBrainsMono-Medium.ttf`, `JetBrainsMono-Bold.ttf` | `JetBrainsMono-OFL.txt` | JetBrains Mono Project Authors |

SIL Open Font License 1.1 allows use, embedding, and redistribution in applications, including alongside closed or differently licensed software, provided the font licence files travel with them. Do not remove the `*-OFL.txt` files.
