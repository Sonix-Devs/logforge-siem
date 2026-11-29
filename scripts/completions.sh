#!/usr/bin/env bash
set -euo pipefail

OUT_DIR="${1:-dist/completions}"
mkdir -p "$OUT_DIR"

for shell in bash zsh fish powershell elvish; do
  cargo run --package logforge-cli --bin logforge -- completions "$shell" > "$OUT_DIR/logforge.$shell"
done
