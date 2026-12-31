#!/bin/bash
# Unpack only the pinned upstream binary distribution. Cache the archive,
# never a previously extracted executable.
set -euo pipefail
version=2.11.2
digest=5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528
mkdir -p target
cache="target/Sparkle-$version.tar.xz"
work=$(mktemp -d target/sparkle.XXXXXX)
trap 'rm -rf "$work"' EXIT
verify() {
  echo "$digest  $1" | shasum -a 256 --check --status
}
if ! [[ -f "$cache" ]] || ! verify "$cache"; then
  curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --retry 3 \
    "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz" \
    -o "$work/download"
  verify "$work/download"
  mv "$work/download" "$cache"
fi
tar -xJf "$cache" -C "$work" ./Sparkle.framework ./LICENSE ./bin
test -x "$work/bin/sign_update"
test -f "$work/Sparkle.framework/Sparkle"
rm -rf target/sparkle
mv "$work" target/sparkle
