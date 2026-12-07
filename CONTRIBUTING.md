# Contributing to LogForge-SIEM

LogForge-SIEM is a local-first SIEM in one SQLite file with a desktop GUI, a
terminal UI and a scriptable CLI. It runs on Linux, macOS and Windows. The
13 crates share one service layer, and every front end calls that layer rather
than touching SQL.

## Set up a development check

You need the stable Rust toolchain (`1.89` or newer), Python 3.9 or newer for
the repository scripts, and on Linux the X11 and Wayland development headers.

| System | Packages before the first build |
|---|---|
| Debian or Ubuntu | `sudo apt-get install -y build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev` |
| Fedora | `sudo dnf install -y gcc pkgconf-pkg-config libxkbcommon-devel wayland-devel libX11-devel` |
| Arch | `sudo pacman -S --needed base-devel pkgconf libxkbcommon wayland libx11` |
| macOS | `xcode-select --install` |
| Windows | The MSVC build tools from the Visual Studio installer |

`rust-toolchain.toml` selects `stable` with `rustfmt` and `clippy`, so a plain
`rustup` install is enough.

```bash
git clone https://github.com/Sonix-Devs/logforge-siem.git
cd logforge-siem
make check
```

`make check` runs the comment check, the diagram check, the documentation
check, `cargo fmt --check`, `clippy -D warnings`, the workspace build without
the GUI, and the whole test suite. It takes several minutes on a cold cache.

| Target | What it does |
|---|---|
| `make check` | Everything CI runs on one machine |
| `make test` | The workspace tests only |
| `make bench` | The benchmarks in `benches/` |
| `make demo` | Load the synthetic demo data into a scratch database |
| `make run` | Build and launch the desktop application |
| `make run-tui` | Build and launch the terminal interface |
| `make fmt` | Format the workspace |
| `make doc` | Build the API documentation with warnings denied |
| `make help` | Print this table |

## Project layout

One crate per responsibility, in dependency order.

| Crate | Responsibility |
|---|---|
| `src/core` | Domain types, errors, clock, configuration |
| `src/store` | SQLite, migrations, queries, FTS5, retention, audit chain |
| `src/ingest` | Sources, the bounded queue, file tailing, listeners |
| `src/parse` | The seven parsers, timestamp normalisation, redaction |
| `src/detect` | Rules, correlation, persisted window state |
| `src/service` | The one façade every front end calls |
| `src/query` | The search grammar and its SQL compiler |
| `src/report` | Markdown, HTML, JSON and CSV exports |
| `src/notify` | The background notifier |
| `src/ui` | The design system: tokens, canvas, motion, widgets, rail |
| `src/gui` | The desktop application |
| `src/tui` | The terminal interface |
| `src/cli` | The `logforge` binary that launches every front end |

## Branch model

`dev` is the only long-lived branch. There is no `main`. Every change lands on
`dev` through a pull request that is squash-merged. A release is a tag on a
commit that is already on `dev`.

## Commits

Commits are Conventional Commits with a scope, written in the imperative mood,
and each one is small enough to review on its own.

| Good | Why it works |
|---|---|
| `feat(parse): add leef custom delimiter support` | Names the crate and the behaviour |
| `fix(store): release the read transaction before the audit write` | Names the symptom |
| `perf(query): reuse the compiled statement per connection` | Names the area and the change |
| `docs(commands): generate the reference from the argument definitions` | Names the file and the reason |

| Avoid | Why |
|---|---|
| `wip` | A commit has to stand alone |
| `fix ci` | No scope and no description of what broke |
| `update stuff` | Neither the area nor the change is named |

The pull request title is a different thing from the commit title. It is a
plain sentence in the imperative mood without a type prefix, for example
`Keep the seven diagrams readable at every width`. It never repeats a commit
title from the same pull request, and a reviewer should understand the change
from that one line.

## Pull requests

1. Open the pull request against `dev` and fill in every section of
   [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md).
2. One concern per pull request. Two unrelated fixes belong in two pull
   requests.
3. The description says what changed, why, how it was verified, and what it
   does not cover.
4. Wait for the checks below. A pull request is merged only when every one of
   them passes.
5. The maintainer squash-merges the pull request. Do not merge your own.

| Required check | Job name in `ci.yml` |
|---|---|
| Formatting | `format` |
| Clippy, comments, diagrams, documentation | `lint` |
| Workspace tests on all three systems | `test` |
| Build without the GUI feature | `build-no-gui` |
| Store and SQL tests | `sql-tests` |
| Licences, bans and advisories | `deny` |
| API documentation | `docs` |
| Command smoke test on all three systems | `smoke` |

CodeQL, the dependency review and the labeler also run on each pull request.

## Issues

Reports use one of the forms in `.github/ISSUE_TEMPLATE/`. Pick the form that
matches the problem; each one asks for the version output, the system, and the
front end where it happened.

| Form | Use it for |
|---|---|
| [Bug report](.github/ISSUE_TEMPLATE/bug_report.yml) | Something does not work as documented |
| [Feature request](.github/ISSUE_TEMPLATE/feature_request.yml) | A capability that does not exist yet |
| [Performance problem](.github/ISSUE_TEMPLATE/performance.yml) | A slow or memory-hungry operation |
| [Documentation problem](.github/ISSUE_TEMPLATE/documentation.yml) | A page that is wrong or unclear |
| [Parser request](.github/ISSUE_TEMPLATE/parser_request.yml) | A log format that is not supported |
| [Detection rule](.github/ISSUE_TEMPLATE/detection_rule.yml) | A rule that should exist or misfires |

Never paste an unredacted log line, a token, or a database file into an issue.

## Labels

`.github/labels.yml` is the source of truth for every label: its name, colour
and a description of at most six words. After you change that file, run
`./scripts/sync-labels.sh` with `gh` authenticated, then
`python3 scripts/render-labels.py` to rebuild the table below. The `lint` job
fails when the table and the file disagree.

<!-- labels:start -->
| Label | Meaning |
|---|---|
| `area:alerts` | Alerts and triage |
| `area:cases` | Cases and exports |
| `area:cli` | Command line |
| `area:detections` | Rules and correlation |
| `area:docs` | Docs and README |
| `area:gui` | Desktop application |
| `area:ingest` | Sources, queue and listeners |
| `area:notifications` | Notifier and delivery |
| `area:parsers` | Parsing and redaction |
| `area:search` | Query language and search |
| `area:storage` | SQLite and retention |
| `area:tui` | Terminal interface |
| `area:ui-system` | Design system and widgets |
| `blocked` | Waiting on something else |
| `breaking-change` | Changes data, flags or settings |
| `bug` | Does not work as documented |
| `chore` | Maintenance |
| `ci` | Workflows and build |
| `dependencies` | Dependency updates |
| `docs` | Documentation |
| `duplicate` | Already reported |
| `enhancement` | Improvement to a capability |
| `feature` | New capability |
| `good first issue` | Good for a first contribution |
| `help wanted` | Contributions welcome |
| `ignore-for-release` | Left out of release notes |
| `in-progress` | Someone is working on it |
| `invalid` | Not valid |
| `needs-info` | Waiting for the reporter |
| `needs-triage` | Waiting for a maintainer |
| `P0-critical` | Blocks use or risks data |
| `P1-high` | Plan for the next release |
| `P2-medium` | Normal priority |
| `P3-low` | Nice to have |
| `performance` | Speed or memory use |
| `ready` | Clear and ready to pick up |
| `refactor` | No behavior difference |
| `security` | Security related |
| `test` | Tests and tooling |
| `wontfix` | Will not be worked on |
<!-- labels:end -->

## Adding a parser

1. Add the variant to `ParserKind` in `src/core/src/domain.rs`.
2. Implement the parser under `src/parse/src/parsers/` and register it in
   `detect_format.rs`.
3. Add a seeded fuzz test in `src/cli/tests/fuzz_parsers.rs` and a case in
   `tests/fuzz/targets.rs` proving that arbitrary and truncated bytes never
   panic.
4. Seed the parser metadata and a sample line in `src/store/src/lib.rs`, and
   describe the format in `docs/USAGE.md`.

## Adding a detection rule type

1. Add the variant to `RuleKind` in `src/core/src/domain.rs`.
2. Implement compilation, evaluation and `PersistedRuleState` serialisation in
   `src/detect/src/engine.rs`.
3. Add a restart test proving that open windows survive a process restart.
4. Document the parameters in `docs/DETECTION_RULES.md`.

## Adding a screen

1. Register the `NavItem` in `src/ui/src/nav_rail.rs` (`NAV_ITEMS`).
2. Add the data methods to `src/service`. No SQL outside `src/store`.
3. Implement the loading, empty, error and ready states in `src/gui` and
   `src/tui`, and the matching subcommand in `src/cli`.
4. Add the capability identifier to the capability lists checked by
   `src/cli/tests/acceptance.rs`.

## Diagrams and images

`docs/diagrams/generate.py` owns every coordinate of the seven diagram pages.
Each page is one column of glass cards 720 units wide, so the text stays at
least 20 units tall and reads on a phone. It checks the geometry and the
measured text width, writes `docs/diagrams/logforge-siem.drawio`, and renders
the SVG files into `docs/images/`. Never edit the workbook or an SVG by hand.

```bash
python3 docs/diagrams/generate.py
./scripts/check-diagrams.sh
```

| Page | Diagram | File | Used in |
|---|---|---|---|
| 1 | LogForge-SIEM layers | `docs/images/architecture.svg` | `README.md` |
| 2 | One line through the pipeline | `docs/images/flow.svg` | `README.md` |
| 3 | Tables and how they relate | `docs/images/data-model.svg` | `docs/DATA_MODEL.md` |
| 4 | Alert states | `docs/images/alert-states.svg` | `docs/USAGE.md` |
| 5 | Six rule types | `docs/images/detection-rules.svg` | `docs/DETECTION_RULES.md` |
| 6 | Front ends and shared layers | `docs/images/front-ends.svg` | `docs/ARCHITECTURE.md` |
| 7 | Ingestion and backpressure | `docs/images/ingestion.svg` | `docs/ARCHITECTURE.md` |

The interface decisions behind the screenshots and the widgets live in
`docs/DESIGN.md`; every number there has a matching constant or test in
`src/ui`.

`scripts/check-diagram-render.py` verifies that each rendered file keeps its
text as text, uses no external resource and no `foreignObject`, stays under
760 units wide, and uses no font below 20 units.

The screenshots and the social preview come from the application itself and
are rendered by the `ui-gallery` binary. `./scripts/render-images.sh` rebuilds
them, and the `lint` job fails when a committed image is behind its source.

## Releasing

A release is cut from `dev` after every required check and CodeQL pass. The
version lives in one place, `version` under `[workspace.package]` in
`Cargo.toml`; every crate inherits it with `version.workspace = true`, so
there is nothing to change per crate.

The steps below are the whole procedure. Replace `X.Y.Z` with the version
being released and run them from a clean checkout of `dev`.

1. Confirm the tree is clean and up to date:

   ```bash
   git switch dev
   git pull --ff-only
   git status --short
   ```

2. Set the version in the package field and in all twelve internal dependency
   lines, which must match it exactly:

   ```bash
   V=X.Y.Z
   sed -i -e "s/^version = \".*\"/version = \"$V\"/" \
          -e "s/\(logforge-[a-z]* = { path = \"[^\"]*\", version = \"\)[^\"]*\"/\1$V\"/" \
          Cargo.toml
   grep -c "version = \"$V\"" Cargo.toml
   ```

   The last line must print `13`: the package version plus the twelve
   `logforge-*` entries. If it prints `1`, only the package version changed
   and `cargo metadata` will reject the workspace. Running the same command
   again at the same version changes nothing, so it is safe to repeat.

3. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`
   and add a fresh empty `## [Unreleased]` above it. The four headings are
   `Added`, `Changed`, `Fixed` and `Security`; keep the order.

4. Run the checks the release workflow will rely on, locally:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace --all-targets
   bash scripts/check-no-comments.sh
   python3 scripts/check-text.py
   python3 scripts/check-docs.py
   python3 scripts/cli-surface.py --check
   bash scripts/check-diagrams.sh
   ```

5. Commit and open the pull request:

   ```bash
   git add -A
   git commit -m "chore(release): prepare X.Y.Z"
   git push origin HEAD:refs/heads/release/X.Y.Z
   gh pr create --base dev --title "Release X.Y.Z" --body "Prepares X.Y.Z."
   ```

6. Squash-merge once `CI`, `CodeQL` and `Dependency Review` are green, then
   update local `dev` and tag the merge commit:

   ```bash
   git switch dev
   git pull --ff-only
   git tag -a vX.Y.Z -m "Release X.Y.Z"
   git push origin vX.Y.Z
   ```

7. The tag starts `release.yml`. It builds three artifacts:
   `logforge-siem-linux-x64.tar.gz`, `logforge-siem-macos-arm64.tar.gz` and
   `logforge-siem-windows-x64.exe`. Each is built for its target triple, gets a
   `.sha256` sibling written by `shasum` or `certutil`, and is attested by
   `actions/attest-build-provenance` in the same job. The workflow then opens a
   **draft** release with all six files and the notes from `.github/release.yml`.

8. Open the draft and check three things before publishing: the six files are
   attached, each archive is non-empty, and each `.sha256` names its own
   artifact. Then publish:

   ```bash
   gh release view vX.Y.Z --json assets --jq '.assets[].name'
   gh release edit vX.Y.Z --draft=false --latest
   ```

To verify a published artifact the way a user would:

```bash
gh release download vX.Y.Z --pattern 'logforge-siem-linux-x64.tar.gz*'
sha256sum --check logforge-siem-linux-x64.tar.gz.sha256
gh attestation verify logforge-siem-linux-x64.tar.gz --repo Sonix-Devs/logforge-siem
```

If a step fails, delete the tag and the draft, fix the problem on `dev`, and
start again from step 1. Never move a published tag; publish a new version.

## Code of conduct and security

[`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) applies to every issue, pull request
and discussion. Report a vulnerability through the private form linked in
[`SECURITY.md`](SECURITY.md), never in a public issue.
