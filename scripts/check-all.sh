#!/usr/bin/env bash
set -euo pipefail

./scripts/check-no-comments.sh
./scripts/check-diagrams.sh
bash scripts/check-image-sizes.sh
python3 scripts/check-docs.py
python3 scripts/cli-surface.py --check
python3 scripts/render-labels.py --check
python3 scripts/check-text.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --package logforge-cli --no-default-features
cargo test --workspace --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
