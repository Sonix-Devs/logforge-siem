# Contributing to LogForge-SIEM

Thank you for your interest in contributing to LogForge-SIEM. Bug reports, fixes, parsers, detection rules and documentation improvements are all welcome.

Everyone taking part is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## AI Usage

You may use AI tools to help with a contribution. You are responsible for everything you submit, however it was written.

- Read and understand every line before you open a pull request. Be ready to explain it and to change it in review.
- If you used AI tools in any way, say so in the pull request description: which tool and what it helped with.
- Run the checks yourself. Do not report a test as passing unless you saw it pass.
- Do not send bulk or unattended contributions. A person has to choose the issue and handle the review.
- Do not post generated comments, summaries or reviews on issues and pull requests.

Pull requests that use AI without saying so, or ignore the other rules above, may be closed without review.

## Asking questions

Use [GitHub Discussions](https://github.com/Sonix-Devs/logforge-siem/discussions) for questions about using or building the project. The issue tracker is for bugs and concrete proposals.

## Reporting issues

Before you open an issue:

1. Read [Troubleshooting](docs/TROUBLESHOOTING.md) and [Known issues](docs/KNOWN_ISSUES.md).
2. Search open and closed issues for the same problem.

File one problem per issue and pick the matching form. A good bug report has:

- the output of `logforge version` and your operating system
- the steps that reproduce the problem
- what you expected and what happened
- a small log sample with secrets and personal data removed

Do not report vulnerabilities in public issues. Follow the [Security Policy](SECURITY.md).

## Contributing code

For anything larger than a small fix, open an issue first so we can agree on the approach.

### Prerequisites

- Rust 1.89 or newer (`rust-toolchain.toml` selects `stable`)
- Python 3 for the repository scripts
- A C compiler for the bundled SQLite

On Debian or Ubuntu:

```bash
sudo apt-get install -y build-essential pkg-config libx11-dev libxkbcommon-dev libwayland-dev
```

### Setup

```bash
git clone https://github.com/Sonix-Devs/logforge-siem.git
cd logforge-siem
cargo build --release --package logforge-cli --bin logforge
```

### Common tasks

| Command | What it does |
|---|---|
| `make test` | Run the workspace tests |
| `make check` | Run every local check |
| `make run` | Start the desktop app |
| `make run-tui` | Start the terminal interface |
| `make demo` | Load demo data and search it |
| `make fmt` | Format the code |

The code lives in `src/`, one crate per area. See [Architecture](docs/ARCHITECTURE.md) for how they fit together.

### Style

- Format with `cargo fmt` and keep `clippy` free of warnings.
- Do not add code comments. `scripts/check-no-comments.sh` rejects them.
- Add a test for every bug fix and new behaviour.
- Write documentation in plain language.

## Branches

| Branch | What it is for |
|---|---|
| `master` | The default branch and the stable code. It only changes for a final release or a confirmed fix. |
| `dev` | Daily work. It changes often, and your pull request goes here. |
| `android-dev` | The Android port. It holds only a README for now and is kept apart from the desktop code. |

## Submitting a pull request

1. Fork the repository and create a branch from `dev`. A clone starts on `master`, so run `git switch dev` first.
2. Make your change and run `make check`.
3. Write your commits as described below.
4. Open a pull request and describe your change. GitHub suggests `master` as the base, so change it to `dev`.

### Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/) with a scope, then a short body that says what changed and why.

```
fix(store): keep the read lock out of the audit write

Writing an audit row no longer waits for long searches.
```

### Pull request title

Write a plain sentence that starts with a verb, such as `Stop searches from blocking the audit log`. Do not copy a commit title. The pull request title becomes the commit title on `dev` after the merge.

### Pull request description

Say what you changed, why, and how to try it. Mention anything you could not run, and put the issue number after `Fixes #` if there is one. The [template](.github/PULL_REQUEST_TEMPLATE.md) has these headings and a checklist.

If you used AI tools, add an `## AI usage` section. If you did not, leave it out.

The description becomes the commit body after the merge, so write it for someone reading the history later.

### Review and merge

A pull request needs one approval, passing checks and no open review threads. Pull requests into `dev` are squash merged and you can delete your branch afterwards. Neither `dev` nor `master` accepts force pushes.

## Releases

When `dev` is ready for a final release, a maintainer opens a pull request from `dev` into `master` and merges it with a merge commit, so the two branches keep the same history. The release is then tagged on `master` as `v<version>`, matching the version in `Cargo.toml`. The release workflow builds the binaries and creates a draft release.

## Contact

For anything that does not belong in an issue or a discussion, write to volanthe@proton.me.
