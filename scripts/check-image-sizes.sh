#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

shopt -s nullglob
images=(docs/images/screenshot-*.png docs/images/social-preview.png assets/brand/social-preview.png)
if [[ ${#images[@]} -eq 0 ]]; then
  printf 'no screenshots or social preview to check yet\n'
  exit 0
fi
python3 -B scripts/check-image-size.py "${images[@]}"
