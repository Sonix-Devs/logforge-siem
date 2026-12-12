#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

out="${1:-target/readme-images}"
mkdir -p "$out"

cargo run --quiet --release -p logforge-ui --bin ui-gallery -- --readme "$out"

cp -f docs/images/screenshot-*.png "$out"/ 2>/dev/null || true
ls -1 "$out"
