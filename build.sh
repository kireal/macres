#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null && [[ -x "$PWD/.work/cargo/bin/cargo" ]]; then
  export CARGO_HOME="$PWD/.work/cargo" RUSTUP_HOME="$PWD/.work/rustup"
  export PATH="$CARGO_HOME/bin:$PATH"
fi
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
# Keep local volume and user directory names out of packaged panic messages.
# Cargo's encoded separator preserves spaces in a volume or project name.
if [[ -z "${RUSTFLAGS+x}" && -z "${CARGO_ENCODED_RUSTFLAGS+x}" ]]; then
  export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=macres"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=/cargo/registry/src"
fi
if [[ "$(uname -sm)" != 'Darwin arm64' ]]; then
  echo 'Build from a native Apple silicon shell on macOS.' >&2
  exit 1
fi
check=0
dmg=0
updates=0
for arg in "$@"; do
  case "$arg" in
    --check) check=1 ;;
    --dmg) dmg=1 ;;
    --updates) updates=1 ;;
    *) echo "Usage: ./build.sh [--check] [--dmg] [--updates]" >&2; exit 2 ;;
  esac
done
mkdir -p target/package
stage="$(mktemp -d "$PWD/target/package/build.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
if (( check )); then
  cargo fmt --check
  rustfmt --edition 2024 --check scripts/dmg-skyline.rs
  xcrun clang -fobjc-arc -Wall -Wextra -Werror -framework AppKit -framework WebKit \
    scripts/check-viewer.m -o "$stage/check-viewer"
  "$stage/check-viewer"
  xcrun clang -fobjc-arc -Wall -Wextra -Werror -framework AppKit -framework CoreGraphics \
    -framework ImageIO -framework IOKit scripts/check-end-process.m -o "$stage/check-end-process"
  "$stage/check-end-process"
  cargo clippy --release --locked --all-targets -- -D warnings
  cargo test --release --locked
  cargo test --release --locked -p macmon --lib
fi
cargo build --release --locked
mkdir -p dist
app="$stage/MacRes.app"
resources="$app/Contents/Resources"
mkdir -p "$resources" "$app/Contents/MacOS"
cp native/Info.plist "$app/Contents/"
cp LICENSE THIRD-PARTY.txt "$resources/"
mkdir -p "$resources/skills"
cp -R .agents/skills/macres-theme "$resources/skills/"
for path in themes/*/theme.json; do
  dir="$(dirname "$path")"
  mkdir -p "$resources/$dir"
  cp "$path" "$dir"/*.png "$resources/$dir/"
done
cp target/release/macres "$app/Contents/MacOS/MacRes"
bash scripts/iconset.sh "$stage/MacRes.iconset"
iconutil -c icns "$stage/MacRes.iconset" -o "$resources/MacRes.icns"
if (( updates )); then
  ./scripts/sparkle.sh
  ./scripts/embed-updater.sh "$app"
fi
plutil -lint "$app/Contents/Info.plist"
lipo "$app/Contents/MacOS/MacRes" -verify_arch arm64
codesign --force --sign "${SIGN_IDENTITY:--}" --options runtime "$app"
codesign --verify --strict --deep --verbose=2 "$app"
ditto -c -k --keepParent "$app" "$stage/MacRes-apple-silicon.zip"
archives=(MacRes-apple-silicon.zip)
if (( dmg )); then
  rustc --edition 2024 scripts/dmg-skyline.rs -o "$stage/draw-skyline"
  xcrun clang -fobjc-arc -Wall -Werror -framework AppKit -framework CoreText \
    scripts/dmg-art.m -o "$stage/draw-background"
  "$stage/draw-skyline" | "$stage/draw-background" "$stage"
  if command -v uv >/dev/null; then
    uv run --no-project --script scripts/package_dmg.py "$stage"
  else
    python3 scripts/package_dmg.py "$stage"
  fi
  hdiutil verify -quiet "$stage/MacRes-apple-silicon.dmg"
  archives+=(MacRes-apple-silicon.dmg)
fi
(cd "$stage" && shasum -a 256 "${archives[@]}" > SHA256SUMS.txt)
rm -rf dist/MacRes.app
mv "$app" dist/
for name in "${archives[@]}" SHA256SUMS.txt; do mv "$stage/$name" dist/; done
if (( ! dmg )); then rm -f dist/MacRes-apple-silicon.dmg; fi
echo "Ready to open: $PWD/dist/MacRes.app"
