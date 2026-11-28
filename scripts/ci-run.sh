#!/usr/bin/env bash
set -uo pipefail

LOG_FILE="$(mktemp)"
trap 'rm -f "$LOG_FILE"' EXIT

"$@" >"$LOG_FILE" 2>&1
STATUS=$?

cat "$LOG_FILE"

if [ "$STATUS" -ne 0 ]; then
  python3 - "$LOG_FILE" "$*" <<'PY'
import sys

path = sys.argv[1]
cmd = sys.argv[2]
with open(path, "r", encoding="utf-8", errors="replace") as fh:
    text = fh.read()
tail = text[-3000:]
encoded = (
    f"Command failed: {cmd}\n" + tail
).replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print(f"::error::{encoded}")
PY
  exit "$STATUS"
fi
