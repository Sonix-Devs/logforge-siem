# Contributing to LogForge-SIEM

## Setup

1. Install the stable Rust toolchain (`1.89` or newer) via `rustup` (`rust-toolchain.toml` selects `stable` with `rustfmt` and `clippy`).
2. On Linux desktops or CI runners building the GUI feature, install X11 and Wayland headers:
   ```bash
   sudo apt-get install -y pkg-config libx11-dev libxkbcommon-dev libwayland-dev
   ```
3. Check the workspace:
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
3. Add a seeded fuzz test in `src/cli/tests/fuzz_parsers.rs` and `tests/fuzz/targets.rs` ensuring arbitrary and truncated byte sequences never panic.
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

## Exporting diagrams

`docs/diagrams/generate.py` owns every coordinate. It lays the seven pages out on a 20 px grid, checks the geometry, writes `docs/diagrams/logforge-siem.drawio`, and renders the seven SVG files into `docs/images/`. Never edit the `.drawio` file by hand.

```bash
python3 docs/diagrams/generate.py
./scripts/check-diagrams.sh
```

To re-export a page from `app.diagrams.net` (for example after a font change), open `docs/diagrams/logforge-siem.drawio`, select the diagram tab, choose **File -> Export as -> SVG**, tick **Include a copy of my diagram**, and overwrite the matching file. Keep the same file names.

| Page | Diagram tab | File | Used in |
|---|---|---|---|
| 1 | Architecture | `docs/images/architecture.svg` | `README.md` |
| 2 | How it works | `docs/images/flow.svg` | `README.md` |
| 3 | Data model | `docs/images/data-model.svg` | `docs/DATA_MODEL.md` |
| 4 | Alert lifecycle | `docs/images/alert-states.svg` | `docs/USAGE.md` |
| 5 | Detection rules | `docs/images/detection-rules.svg` | `docs/DETECTION_RULES.md` |
| 6 | Front ends | `docs/images/front-ends.svg` | `docs/ARCHITECTURE.md` |
| 7 | Ingestion and backpressure | `docs/images/ingestion.svg` | `docs/ARCHITECTURE.md` |

Each diagram appears exactly once in the documentation. Add a new page in `docs/diagrams/generate.py` rather than reusing an existing file in a second place.

## Review checklist

- `make check` passes without warnings.
- New SQLite schema changes are added as new numbered migration files; released migrations are never edited.
- User input reaches SQLite strictly via bound parameters.
- WCAG 2.2 AA contrast tests pass across Light, Dark, High Contrast, and alternate palettes.

## Releasing

Releases are cut by a repository administrator from `dev` after all required CI checks (`format`, `lint`, `test`, `build-no-gui`, `sql-tests`, `deny`, `docs`, `smoke`) and CodeQL pass:

1. Update `CHANGELOG.md` and the workspace version in `Cargo.toml`, open a pull request to `dev`, and squash-merge once green.
2. Create and push an immutable signed release tag `vX.Y.Z` on the merged `dev` commit:
   ```bash
   git checkout dev
   git pull origin dev
   git tag -a v0.1.0 -m "Release v0.1.0"
   git push origin v0.1.0
   ```
3. `.github/workflows/release.yml` builds `logforge-siem-linux-x64.tar.gz`, `logforge-siem-macos-arm64.tar.gz`, and `logforge-siem-windows-x64.exe`, attaches a GitHub build provenance attestation (`actions/attest-build-provenance`) to each asset, and creates a draft release from `.github/release.yml`.
4. Review the draft release notes on GitHub and publish the release.
