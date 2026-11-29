#!/usr/bin/env bash
set -euo pipefail

./scripts/check-no-comments.sh
./scripts/check-diagrams.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --package logforge-cli --no-default-features
cargo test --workspace --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
