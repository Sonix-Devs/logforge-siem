#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

python3 -B docs/diagrams/generate.py --check-only
printf 'diagram geometry and rendered SVG files are current\n'
