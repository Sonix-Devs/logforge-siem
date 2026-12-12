#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ ! -r /proc/self/status ]]; then
  printf 'MEASURED_RSS_NOTE: peak resident memory needs Linux /proc\n'
  exit 0
fi

bin="${1:-target/release/logforge}"
if [[ ! -x "$bin" ]]; then
  printf 'no binary at %s\n' "$bin"
  exit 1
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
export LOGFORGE_DB="$scratch/memory.db"

peak_mb() {
  local pid="$1"
  local best=0
  while kill -0 "$pid" 2>/dev/null; do
    local value
    value=$(awk '/^VmHWM:/ {print $2}' "/proc/$pid/status" 2>/dev/null || echo "")
    if [[ -n "$value" && "$value" -gt "$best" ]]; then
      best="$value"
    fi
    sleep 0.005
  done
  awk -v kb="$best" 'BEGIN {printf "%.2f", kb/1024}'
}

measure() {
  local label="$1"
  shift
  "$@" >/dev/null 2>&1 &
  local pid=$!
  local peak
  peak=$(peak_mb "$pid")
  wait "$pid" || true
  printf '%s: %s\n' "$label" "$peak"
}

"$bin" demo load >/dev/null 2>&1 || "$bin" demo seed >/dev/null 2>&1 || true

measure MEASURED_RSS_CLI_MB "$bin" events search "host:srv04" --limit 5
measure MEASURED_RSS_TUI_MB "$bin" tui --frames 3
