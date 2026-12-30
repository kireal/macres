#!/bin/bash
# Create the standard and Retina representations from the 1024px Dock artwork.
set -euo pipefail
out="${1:?expected an output .iconset directory}"
source_png="$(dirname "$0")/../assets/AppIcon.png"
mkdir -p "$out"
for points in 16 32 128 256 512; do
  for scale in 1 2; do
    size=$((points * scale))
    suffix=""
    if (( scale == 2 )); then suffix="@2x"; fi
    dest="$out/icon_${points}x${points}${suffix}.png"
    if (( size == 1024 )); then
      cp "$source_png" "$dest"
    else
      /usr/bin/sips -z "$size" "$size" "$source_png" --out "$dest" >/dev/null
    fi
  done
done
