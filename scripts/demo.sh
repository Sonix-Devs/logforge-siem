#!/usr/bin/env bash
set -euo pipefail

DB_PATH="${LOGFORGE_DB:-./logforge-demo.db}"
cargo run --release --package logforge-cli --bin logforge -- --db "$DB_PATH" demo load
cargo run --release --package logforge-cli --bin logforge -- --db "$DB_PATH" search "severity:high OR severity:critical" --limit 20
