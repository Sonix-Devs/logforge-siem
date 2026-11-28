# Known Issues and Unverified Areas

1. **Interactive desktop window and native OS notification popups on headless CI:**
   - **Symptom:** Headless CI runners do not run an interactive desktop compositor for human visual inspection of `logforge gui` or desktop notification banners (`notify-send` / LaunchAgents / Windows autostart).
   - **Affected platforms:** Linux, macOS, Windows headless CI environments.
   - **Mitigation / Workaround:** `GuiApp` and `Canvas` frame rendering, layout, contrast ratios, and navigation rail animations are exercised headlessly in unit and integration tests (`capability_matrix_and_case_export_integrity_across_cli_tui_and_gui`). Run `logforge gui` and `cargo run --package logforge-ui --bin ui-gallery` on a workstation desktop to inspect live window presentation.

2. **1,000,000-line Criterion benchmark numbers:**
   - **Symptom:** `docs/PERFORMANCE.md` awaits recorded wall-clock measurements from `make bench` on dedicated hardware.
   - **Affected platforms:** All platforms (documentation measurement record).
   - **Workaround:** Run `./scripts/bench.sh` locally on target hardware to record baseline throughput figures.

3. **Maintainer visual assets pending:**
   - **Symptom:** App icons (`assets/icon/*`), architecture/flow/state SVG diagrams (`docs/images/*.svg`), and demo screenshots (`docs/images/screenshot-*.png`) are created by the maintainer and are not yet committed.
   - **Workaround:** Runtime PNG loading in `src/gui` tolerates missing icon files without error.
