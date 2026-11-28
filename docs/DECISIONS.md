# Engineering Decisions

- **2026-11-28 — Windowing and custom UI rendering:** Chose `winit` `0.30` + `softbuffer` `0.4` strictly for native OS window creation, input delivery, and presenting our `0RGB` `Canvas` buffer, with every visible widget, chart, table, and the animated navigation rail written from scratch in `src/ui`.
- **2026-11-28 — Dark brand token contrast adjustment:** Adjusted the starting dark brand blue `#3A5BC0` slightly to `#3556BD` so white text (`#FFFFFF`) achieves `>= 4.5:1` WCAG 2.2 AA contrast while maintaining `>= 3.0:1` non-text contrast against the `#121A2B` dark surface.
- **2026-11-28 — Bundled SQLite + FTS5:** Enabled `rusqlite` `0.43` with `bundled`, `backup`, and `functions` features (`modern_sqlite` compiles SQLite with `SQLITE_ENABLE_FTS5`), avoiding system SQLite version drift across Linux, macOS, and Windows.
- **2026-11-28 — CIDR matching in SQL:** Registered a deterministic `ip_in_cidr(col, ?)` SQLite scalar backed by `ipnet` so IPv4 and IPv6 CIDR queries compose cleanly inside arbitrary boolean `AND`/`OR`/`NOT` SQL expressions with bound parameters.
- **2026-11-28 — Optional GUI cargo feature:** Made `logforge-gui` default-enabled via the `gui` feature on `logforge-cli` while keeping `--no-default-features` headless-clean for the `build-no-gui` CI check and server deployments.
