#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

profile_bin="target/release/logforge"
if [[ ! -x "$profile_bin" ]]; then
  profile_bin="target/debug/logforge"
fi
if [[ ! -x "$profile_bin" ]]; then
  printf 'no logforge binary; run cargo build first\n'
  exit 1
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
export LOGFORGE_DB="$scratch/rss.db"

peak_rss_kb() {
  local pid="$1"
  local best=0
  for _ in $(seq 1 200); do
    if [[ -r "/proc/$pid/status" ]]; then
      local value
      value=$(awk '/^VmHWM:/ {print $2}' "/proc/$pid/status" 2>/dev/null || echo 0)
      if [[ -n "${value:-}" && "$value" -gt "$best" ]]; then
        best="$value"
      fi
    fi
    if ! kill -0 "$pid" 2>/dev/null; then
      break
    fi
    sleep 0.01
  done
  printf '%s' "$best"
}

run_and_measure() {
  local label="$1"
  shift
  "$@" >/dev/null 2>&1 &
  local pid=$!
  local peak
  peak=$(peak_rss_kb "$pid")
  wait "$pid" || true
  printf '%s %s\n' "$label" "$peak"
}

"$profile_bin" demo load >/dev/null 2>&1 || true

read -r cli_label cli_kb < <(run_and_measure "cli" "$profile_bin" events search "host:srv04" --limit 5)
printf 'MEASURED_RSS_CLI_MB: %.2f\n' "$(awk -v kb="$cli_kb" 'BEGIN {print kb/1024}')"

printf 'cli peak %s KB\n' "$cli_kb"
