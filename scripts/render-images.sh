#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

check_only=0
if [[ "${1:-}" == "--check" ]]; then
  check_only=1
fi

render_dir="$(mktemp -d)"
trap 'rm -rf "$render_dir"' EXIT

render() {
  local screen="$1"
  local look="$2"
  local out="$3"
  local args=(--screen "$screen" --expanded --dark "--$look" --out "$out")
  cargo run --quiet --release --package logforge-ui --bin ui-gallery -- "${args[@]}" >/dev/null
  printf 'rendered %s\n' "$out"
}

render overview glass "$render_dir/overview.png"
render search solid "$render_dir/search.png"
render alerts solid "$render_dir/alerts.png"
render cases solid "$render_dir/cases.png"

python3 -B scripts/crop-image.py "$render_dir/overview.png" 0 0 248 900 \
  "$render_dir/nav-rail.png"
python3 -B scripts/render-social-preview.py "$render_dir/social-preview.png"

failed=0
publish() {
  local src="$1"
  local dst="$2"
  if [[ $check_only -eq 1 ]]; then
    if cmp -s "$src" "$dst"; then
      printf 'ok    %s\n' "$dst"
    else
      printf 'stale %s (run ./scripts/render-images.sh)\n' "$dst"
      failed=1
    fi
  else
    cp "$src" "$dst"
    printf 'wrote %s\n' "$dst"
  fi
}

publish "$render_dir/overview.png" docs/images/screenshot-overview.png
publish "$render_dir/search.png" docs/images/screenshot-search.png
publish "$render_dir/alerts.png" docs/images/screenshot-alerts.png
publish "$render_dir/cases.png" docs/images/screenshot-cases.png
publish "$render_dir/nav-rail.png" docs/images/screenshot-nav-rail.png
publish "$render_dir/social-preview.png" docs/images/social-preview.png

python3 -B scripts/check-image-size.py docs/images/screenshot-*.png docs/images/social-preview.png

if [[ $check_only -eq 1 ]]; then
  exit "$failed"
fi
printf 'rendered the screenshots and the social preview\n'
