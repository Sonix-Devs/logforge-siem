#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

python3 -B docs/diagrams/generate.py --check-only
python3 -B scripts/check-diagram-render.py
printf 'diagram geometry, workbook and rendered files are current\n'
