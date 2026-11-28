# Third-Party Notices

LogForge-SIEM uses free and open-source Rust crates from crates.io under permissive compatible licenses, verified in CI by `cargo deny`.

| Crate | License | Purpose |
|---|---|---|
| `rusqlite` / `libsqlite3-sys` | MIT (SQLite C source: Public Domain) | Embedded SQLite engine, FTS5, WAL, and online backup |
| `serde` | MIT OR Apache-2.0 | Serialization traits |
| `serde_json` | MIT OR Apache-2.0 | JSON parsing and formatting |
| `thiserror` | MIT OR Apache-2.0 | Structured error derivation |
| `chrono` | MIT OR Apache-2.0 | UTC and offset date/time arithmetic |
| `chrono-tz` | MIT OR Apache-2.0 | IANA timezone database |
| `clap` / `clap_complete` / `clap_mangen` | MIT OR Apache-2.0 | CLI parser, shell completions, ROFF manpage |
| `regex` | MIT OR Apache-2.0 | Secret redaction pattern matching |
| `sha2` | MIT OR Apache-2.0 | SHA-256 deduplication and audit log hash chain |
| `hex` | MIT OR Apache-2.0 | Hexadecimal digest encoding |
| `crossterm` | MIT | Terminal raw mode and ANSI I/O |
| `winit` | Apache-2.0 | Native desktop window and input events |
| `softbuffer` | MIT OR Apache-2.0 | Framebuffer surface presentation |
| `png` | MIT OR Apache-2.0 | Runtime PNG decoding and chart PNG export |
| `csv` | Unlicense OR MIT | CSV import and export |
| `toml` | MIT OR Apache-2.0 | Configuration serialization |
| `ipnet` | MIT OR Apache-2.0 | IPv4 and IPv6 CIDR parsing and containment |
| `rand` / `rand_chacha` | MIT OR Apache-2.0 | Seeded deterministic demo generator and fuzz corpus |
| `font8x8` | MIT | Crisp bitmap glyph bitmaps for software canvas |
| `dirs` | MIT OR Apache-2.0 | Per-user data and configuration paths |
| `glob` | MIT OR Apache-2.0 | Directory watch glob expansion |
| `tempfile` | MIT OR Apache-2.0 | Isolated temporary files in tests and benchmarks |
| `criterion` | Apache-2.0 OR MIT | Micro and pipeline benchmarking |
