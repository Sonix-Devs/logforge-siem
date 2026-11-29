# Known Issues and Unverified Areas

1. **Live desktop window visual inspection and pointer hit-testing depth:**
   - **Symptom:** CI runners execute without a human-monitored X11, Wayland, Quartz, or Win32 desktop session, so `logforge gui` has only been exercised via headless `GuiApp::render_frame` framebuffer rendering rather than inspected on a physical display. In addition, secondary mouse interactions (dragging column dividers, pointer-brushing chart time ranges, and multi-field creation modals) rely on keyboard shortcuts or CLI subcommands (`logforge source add`, `logforge rule add`, `logforge config set`).
   - **Affected platforms:** Linux, macOS, Windows desktop GUI (`src/gui`).
   - **Workaround:** Run `logforge gui` and `cargo run --package logforge-ui --bin ui-gallery -- --out gallery.png` on a desktop workstation to inspect visual layout, and use CLI commands or keyboard shortcuts (`Ctrl+K`, `[`, `/`, `a`, `d`, `z`) for mutations.

2. **Native desktop notification popups (`logforge notifier run`):**
   - **Symptom:** Per-user autostart file generation and secret-free payload formatting are unit-tested, whereas live desktop notification banners depend on an active D-Bus / Notification Center session.
   - **Affected platforms:** Headless Linux, macOS, and Windows environments.
   - **Workaround:** Verify in-app notifications in the Notifications screen or `logforge --format json doctor` on headless hosts.

3. **Maintainer visual assets pending:**
   - **Symptom:** App icons (`assets/icon/*`), SVG diagrams (`docs/images/*.svg`), and demo screenshots (`docs/images/screenshot-*.png`) are authored by the maintainer and are not yet present in the repository.
   - **Workaround:** `try_load_png_rgba` tolerates absent icon files cleanly at runtime, while `assets/brand/sonix-devs.png` is present and active.
