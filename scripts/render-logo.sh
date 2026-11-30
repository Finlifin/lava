#!/usr/bin/env bash
# Regenerate the checked-in Windows icon from the SVG (librsvg + ImageMagick).
set -euo pipefail
repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temp_dir=$(mktemp -d)
trap 'rm -rf -- "$temp_dir"' EXIT
rsvg-convert -w 256 -h 256 "$repo_root/assets/lava.svg" -o "$temp_dir/lava.png"
magick "$temp_dir/lava.png" -define icon:auto-resize=256,128,64,48,32,16 "$repo_root/assets/lava.ico"
