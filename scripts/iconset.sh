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
    # The master has an 824px face. Trim only transparent padding for
    # smaller Finder sizes so both edges land on whole pixels.
    case "$size" in
      16|32)  canvas=942 ;;  # 14/16 and 28/32
      64|128) canvas=1014 ;; # 52/64 and 104/128
      1024)   cp "$source_png" "$dest"; continue ;;
      *)      canvas=1024 ;;
    esac
    input="$source_png"
    if (( canvas < 1024 )); then
      /usr/bin/sips -c "$canvas" "$canvas" "$source_png" --out "$dest" >/dev/null
      input="$dest"
    fi
    /usr/bin/sips -z "$size" "$size" "$input" --out "$dest" >/dev/null
  done
done
