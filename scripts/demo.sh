#!/usr/bin/env bash
set -euo pipefail

if [ -n "${LOGFORGE_DB:-}" ]; then
  cargo run --release --package logforge-cli --bin logforge -- --db "$LOGFORGE_DB" demo load
  cargo run --release --package logforge-cli --bin logforge -- --db "$LOGFORGE_DB" search "severity:high OR severity:critical" --limit 20
else
  cargo run --release --package logforge-cli --bin logforge -- demo load
  cargo run --release --package logforge-cli --bin logforge -- search "severity:high OR severity:critical" --limit 20
fi
