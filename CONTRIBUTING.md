# Contributing to LogForge-SIEM

## Setup

1. Install the stable Rust toolchain (`1.89` or newer) via `rustup` (`rust-toolchain.toml` selects `stable` with `rustfmt` and `clippy`).
2. On Linux desktops or CI runners building the GUI feature, install X11 and Wayland headers:
   ```bash
   sudo apt-get install -y pkg-config libx11-dev libxkbcommon-dev libwayland-dev
   ```
3. Verify the workspace:
   ```bash
   make check
   ```

## Branch, commit, and zero-comment conventions

- All pull requests target `dev`. Never create `main` or `master`.
- Write small, scoped Conventional Commits in imperative mood: `feat(parse): add leef custom delimiter support`.
- Give each pull request a plain, readable imperative sentence title without a commit-type prefix, and fill out `.github/PULL_REQUEST_TEMPLATE.md` completely.
- **No comments in code or configuration:** Do not add Rust (`//`, `///`, `//!`, `/* */`), SQL (`--`, `/* */`), shell, YAML, TOML, or Makefile comments anywhere in the repository. Keep only script shebangs (`#!`), Rust attributes (`#[...]`, `#![...]`), and version trailers after 40-char pinned GitHub Action SHAs in `.github/workflows/*.yml`. Choose self-explanatory identifiers and place architectural or behavioral explanations in `docs/`. `./scripts/check-no-comments.sh` enforces this rule in `make check` and CI (`lint`).

## Adding a parser

1. Add the variant to `ParserKind` in `src/core/src/domain.rs`.
2. Implement the parser under `src/parse/src/parsers/` and wire it into `detect_format.rs`.
3. Add a seeded fuzz test in `src/cli/tests/fuzz_parsers.rs` and `tests/fuzz/targets.rs` verifying that arbitrary and truncated byte sequences never panic.
4. Seed its metadata and sample line in `src/store/src/lib.rs` and document it in `docs/USAGE.md`.

## Adding a detection rule type

1. Add the variant to `RuleKind` in `src/core/src/domain.rs`.
2. Implement compilation, evaluation, and `PersistedRuleState` serialization in `src/detect/src/engine.rs`.
3. Add a restart-persistence unit test proving open windows survive process restarts.
4. Document the rule parameters in `docs/DETECTION_RULES.md`.

## Adding a screen

1. Register the `NavItem` in `src/ui/src/nav_rail.rs` (`NAV_ITEMS`).
2. Expose data methods in `src/service` (no SQL outside `src/store`).
3. Implement loading, empty, error, and ready states in `src/gui` and `src/tui`, plus matching CLI subcommands in `src/cli`.
4. Add the capability identifier to `CLI_CAPABILITIES`, `TUI_CAPABILITIES`, and `GUI_CAPABILITIES` in `src/cli/tests/acceptance.rs`.

## Running fuzzers and benchmarks

```bash
cargo test --package logforge-cli --test fuzz_parsers
make bench
```

## Review checklist

- `make check` passes without warnings.
- New SQLite schema changes are added as new numbered migration files; released migrations are never edited.
- User input reaches SQLite strictly via bound parameters.
- WCAG 2.2 AA contrast tests pass across Light, Dark, High Contrast, and alternate palettes.
