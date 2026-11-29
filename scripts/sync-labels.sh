#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

python3 - <<'PY'
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path("scripts").resolve()))
from importlib.machinery import SourceFileLoader

labels = SourceFileLoader("labels", "scripts/render-labels.py").load_module()
entries = labels.parse_labels(Path(".github/labels.yml").read_text(encoding="utf-8"))
existing = subprocess.run(
    ["gh", "label", "list", "--limit", "200", "--json", "name,color,description"],
    capture_output=True,
    text=True,
    check=True,
).stdout
import json

current = {item["name"]: item for item in json.loads(existing)}
failures = 0
for name, color, description in entries:
    have = current.get(name)
    if have and have["color"].upper() == color.upper() and (have["description"] or "") == description:
        continue
    result = subprocess.run(
        [
            "gh",
            "label",
            "create",
            name,
            "--force",
            "--color",
            color,
            "--description",
            description,
        ],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        print(f"failed to sync {name}: {result.stderr.strip()}", file=sys.stderr)
        failures += 1
    else:
        print(f"synced {name}")
print(f"{len(entries)} labels, {failures} failures")
sys.exit(1 if failures else 0)
PY
