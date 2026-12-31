#!/bin/bash
# Test the portable archive independently of the build and working tree.
set -euo pipefail
case "$#:${1:-}" in
  0:) package_only=0 ;;
  1:--package-only) package_only=1 ;;
  *) echo 'Usage: ./scripts/smoke.sh [--package-only]' >&2; exit 2 ;;
esac
cd "$(dirname "$0")/../dist"
project_root="$(cd .. && pwd)"
shasum -a 256 -c SHA256SUMS.txt
tmp="$(mktemp -d)"
volume="$tmp/volume"
mounted=0
cleanup() {
  if (( mounted )); then hdiutil detach -quiet "$volume" || return 1; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
ditto -x -k MacRes-apple-silicon.zip "$tmp"
diff -qr MacRes.app "$tmp/MacRes.app"
if [[ -e MacRes-apple-silicon.dmg ]]; then
  hdiutil verify -quiet MacRes-apple-silicon.dmg
  mkdir "$volume"
  hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$volume" MacRes-apple-silicon.dmg
  mounted=1
  test "$(readlink "$volume/Applications")" = /Applications
  test -s "$volume/.background.tiff"
  test -s "$volume/.DS_Store"
  codesign --verify --deep --strict "$volume/MacRes.app"
  diff -qr "$volume/MacRes.app" "$tmp/MacRes.app"
  hdiutil detach -quiet "$volume"
  mounted=0
  echo "ZIP and disk image contain the same signed app."
fi
cd "$tmp"
app=MacRes.app
bin="$app/Contents/MacOS/MacRes"
codesign --verify --strict --deep --verbose=2 "$app"
codesign --display --verbose=3 "$app" 2>&1 | grep 'flags=.*runtime'
plutil -lint "$app/Contents/Info.plist"
helper="$app/Contents/Helpers/MacResUpdater.app/Contents"
if plutil -extract SUFeedURL raw "$app/Contents/Info.plist" >/dev/null 2>&1; then
  test -x "$helper/MacOS/MacResUpdater"
  test -x "$helper/Frameworks/Sparkle.framework/Sparkle"
  test -s "$app/Contents/Resources/Sparkle-LICENSE"
  otool -L "$helper/MacOS/MacResUpdater" | grep '@rpath/Sparkle.framework/'
  for key in SUFeedURL SUPublicEDKey SURequireSignedFeed SURequireFeedBundleIdentifier \
      SUVerifyUpdateBeforeExtraction SURelaunchHostBundle; do
    test "$(plutil -extract "$key" raw "$app/Contents/Info.plist")" = \
         "$(plutil -extract "$key" raw "$project_root/native/Updates.plist")"
  done
else
  test ! -e "$helper"
  if plutil -extract SUPublicEDKey raw "$app/Contents/Info.plist" >/dev/null 2>&1; then
    echo "Unexpected update key without a feed" >&2
    exit 1
  fi
fi
icon="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$app/Contents/Info.plist")"
iconutil -c iconset "$app/Contents/Resources/$icon" -o MacRes.iconset
for size in 16 32 128 256 512; do
  test -s "MacRes.iconset/icon_${size}x${size}.png"
  test -s "MacRes.iconset/icon_${size}x${size}@2x.png"
done
test "$(lipo -archs "$bin")" = arm64
minimum="$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$app/Contents/Info.plist")"
test "$minimum" = 13.0
test "$(xcrun vtool -show-build "$bin" | awk '$1 == "minos" {print $2}')" = "$minimum"
otool -L "$bin" | awk 'NR > 1 && $1 !~ /^\/(usr\/lib|System\/Library)\// {print; bad=1} END {exit bad}'
# Optional hardware interfaces must not become launch-time dependencies.
nm -u "$bin" | awk '/_IOReport|_IOHIDEvent|_IOHIDService/ {print; bad=1} END {exit bad}'
# Exercise a symlinked CLI on PATH, including a directory with a space.
# The CLI must work without Metal, a recorded database or an SSH login.
mkdir home "CLI bin"
ln -s "$PWD/$bin" "CLI bin/macres"
cli_home=home
cli() {
  env -i HOME="$tmp/$cli_home" PATH="$tmp/CLI bin:/usr/bin:/bin:/usr/sbin:/sbin" TMPDIR="$tmp" macres "$@"
}
version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
test "$(cli --version)" = "MacRes $version"
cli swarm --help > help.txt
grep -q 'macres swarm report' help.txt
rc=0
cli swarm load --since 1m --json > empty.json || rc=$?
test "$rc" = 3
python3 -c 'import json; assert json.load(open("empty.json"))["exit_code"] == 3'
test ! -e "home/Library/Application Support/MacRes/History"
cli swarm board --json | python3 -c 'import json,sys; assert json.load(sys.stdin)["jobs"] == []'
test ! -e "home/Library/Application Support/MacRes/History"
python3 "$project_root/scripts/check-jobs.py" "$bin"
python3 "$project_root/scripts/check-fleets.py" "$bin"
cli settings --help > settings.txt
grep -q 'macres settings configure' settings.txt
python3 "$project_root/scripts/check-themes.py" "$bin" "$app/Contents/Resources/skills/macres-theme"
rc=0
cli settings status --json --private > settings-status.json || rc=$?
test "$rc" = 3
python3 -c 'import json; assert json.load(open("settings-status.json"))["exit_code"] == 3'
cli viewer --help > viewer.txt
grep -q 'macres viewer configure' viewer.txt
rc=0
cli http status --json --private > status.json || rc=$?
test "$rc" = 3
python3 -c 'import json; assert json.load(open("status.json"))["exit_code"] == 3'
test ! -e "home/Library/Application Support/MacRes/IPC"
# Exercise writes in a separate profile that is never opened by the GUI.
mkdir edits
cli_home=edits
cli swarm add example.invalid --label Example --dry-run --json > preview.json
test ! -e "edits/Library/Application Support/MacRes/swarm.json"
cli swarm add example.invalid --label Example --json > added.json
cli swarm containers example.invalid --state on --dry-run --json > preview-containers.json
cli swarm hosts --private --json > original.json
cli swarm containers example.invalid --state on --json > enable-containers.json
cli swarm hosts --private --json > saved.json
cli swarm remove example.invalid --json > removed.json
python3 - <<'PY'
import json
def load(name):
    with open(name + ".json") as f:
        return json.load(f)
assert load("preview")["would_change"] and not load("preview")["changed"]
assert load("added")["changed"] and len(load("saved")["hosts"]) == 1
assert load("preview-containers")["would_change"] and not load("preview-containers")["changed"]
assert not load("original")["hosts"][0]["containers"]
assert load("enable-containers")["changed"] and load("saved")["hosts"][0]["containers"]
assert "example.invalid" not in json.dumps(load("saved"))
assert load("removed")["changed"] and not load("removed")["hosts"]
PY
cli_home=home
echo "Linked CLI $version can run headlessly, manage a saved host and leave no history."
# A hosted macOS VM can verify the complete package without a Metal device.
if (( package_only )); then
  echo "Package verified for arm64 macOS $minimum. Skipped the interactive Metal launches."
  exit 0
fi
# Hide Homebrew, Rust, and the developer's home. Allow a bounded time for
# Metal to create its pipeline during a cold start.
test_view() {
  local view="$1"
  shift
  env -i HOME="$tmp/home" PATH=/usr/bin:/bin:/usr/sbin:/sbin TMPDIR="$tmp" \
    "$bin" --view "$view" --snapshot "$tmp/$view.png" --private --after 3 "$@" 2>"$view.log" &
  local pid=$!
  for n in {1..60}; do
    if ! kill -0 "$pid" 2>/dev/null; then break; fi
    sleep .5
  done
  if kill -0 "$pid" 2>/dev/null; then
    echo "Timeout waiting for $view" >&2
    kill "$pid"
    return 1
  fi
  wait "$pid" || { cat "$view.log" >&2; return 1; }
  grep 'MacRes • Metal' "$view.log"
  test -s "$view.png"
  sips -g pixelWidth -g pixelHeight "$view.png"
}
test_view byte --size 1440x810
test_view cpu --size 920x610 --counters-only --still
test_view tree --size 960x630 --counters-only --still
test_view tasks --size 960x630 --counters-only --still
test_view usage --size 960x630 --counters-only --still
test_view groups --size 1120x716 --still
test_view swarm --size 1100x768 --still
test_view swarm-overview --size 740x480 --still
test_view swarm-tree --size 1080x720 --counters-only --still
test_view swarm-groups --size 1080x720 --counters-only --still
test_view swarm-tasks --size 1080x720 --counters-only --still
test_view swarm-usage --size 1080x720 --counters-only --still
test_view swarm-byte --size 1440x850 --counters-only --still
test_view fleet-tasks --size 1080x720 --counters-only --still
test_view fleet-tree --size 1080x720 --counters-only --still
test_view fleet-launchers --size 1080x720 --counters-only --still
test_view report --size 740x480 --counters-only --still
test_view agents --size 1100x720 --counters-only --still
test_view fleets --size 740x480 --counters-only --still
test_view history --size 1080x720 --still
test_view viewer --size 1080x720 --still
test ! -e "home/Library/Application Support/MacRes/IPC"
test ! -e "home/Library/Application Support/MacRes/History"
test ! -e "home/Library/Application Support/MacRes/preferences.ini"
test ! -e "home/Library/Application Support/MacRes/swarm.json"
test ! -e "home/Library/Application Support/MacRes/Fleets"
