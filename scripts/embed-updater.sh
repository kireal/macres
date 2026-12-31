#!/bin/bash
# Before signing the outer app, add release-only settings and a small
# accessory app. Only the accessory needs to load an ad hoc framework.
set -euo pipefail
app=${1:?Expected a MacRes app bundle}
identity=${SIGN_IDENTITY:--}
info="$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Merge native/Updates.plist' "$info"
helper="$app/Contents/Helpers/MacResUpdater.app"
contents="$helper/Contents"
mkdir -p "$contents/MacOS" "$contents/Frameworks"
plist="$contents/Info.plist"
plutil -create xml1 "$plist"
plutil -insert CFBundleIdentifier -string "$(plutil -extract CFBundleIdentifier raw "$info").Updater" "$plist"
plutil -insert CFBundleName -string 'MacRes Updater' "$plist"
plutil -insert CFBundleExecutable -string MacResUpdater "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert LSUIElement -bool YES "$plist"
for key in CFBundleVersion CFBundleShortVersionString LSMinimumSystemVersion; do
  plutil -insert "$key" -string "$(plutil -extract "$key" raw "$info")" "$plist"
done
xcrun clang -mmacosx-version-min=13.0 -O2 -fobjc-arc -Wall -Wextra -Werror \
  -F target/sparkle -framework Sparkle -framework AppKit -Wl,-rpath,@executable_path/../Frameworks \
  native/UpdateHelper.m -o "$contents/MacOS/MacResUpdater"
cp target/sparkle/LICENSE "$app/Contents/Resources/Sparkle-LICENSE"
framework="$contents/Frameworks/Sparkle.framework"
ditto --noextattr --norsrc target/sparkle/Sparkle.framework "$framework"
# Preserve the upstream ad hoc signatures unless using a signing identity.
# With a Team ID, sign inside out and enable library validation everywhere.
if [[ "$identity" == - ]]; then
  codesign --force --sign - "$helper"
else
  version="$framework/Versions/B"
  for component in "$version"/XPCServices/{Downloader,Installer}.xpc "$version/Autoupdate" \
      "$version/Updater.app" "$framework" "$helper"; do
    codesign --force --options runtime --sign "$identity" "$component"
  done
fi
codesign --verify --deep --strict "$helper"
