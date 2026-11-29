#!/usr/bin/env bash
set -euo pipefail

./scripts/check-no-comments.sh
python3 -B ./docs/diagrams/generate.py
git diff --exit-code ./docs/diagrams/logforge-siem.drawio
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --package logforge-cli --no-default-features
cargo test --workspace --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
