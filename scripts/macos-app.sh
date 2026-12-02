#!/bin/sh
# Wraps a built cocaine binary in a macOS app bundle, so it can be started
# from Spotlight, Launchpad or Finder like any other app.
#
#   scripts/macos-app.sh path/to/cocaine VERSION OUT_DIR   ->  OUT_DIR/cocaine.app
#
# LSUIElement makes it a menu bar app: no Dock icon, no app switcher entry.
# On macOS the bundle is ad-hoc signed (Apple silicon needs a signature on
# anything it runs); elsewhere it is only assembled, for tests.
set -eu

[ $# -eq 3 ] || { echo "usage: $0 path/to/cocaine VERSION OUT_DIR" >&2; exit 2; }
bin=$1
version=${2#v}
out=$3
root=$(cd "$(dirname "$0")/.." && pwd)

app="$out/cocaine.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/cocaine"
chmod 755 "$app/Contents/MacOS/cocaine"
cp "$root/assets/cocaine.icns" "$app/Contents/Resources/cocaine.icns"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>cocaine</string>
  <key>CFBundleDisplayName</key>
  <string>cocaine</string>
  <key>CFBundleIdentifier</key>
  <string>com.nexburst.cocaine</string>
  <key>CFBundleExecutable</key>
  <string>cocaine</string>
  <key>CFBundleIconFile</key>
  <string>cocaine</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$version</string>
  <key>CFBundleVersion</key>
  <string>$version</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>LSUIElement</key>
  <true/>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.utilities</string>
  <key>NSHumanReadableCopyright</key>
  <string>MIT License</string>
</dict>
</plist>
PLIST
printf 'APPL????' >"$app/Contents/PkgInfo"

if [ "$(uname -s)" = Darwin ]; then
  plutil -lint "$app/Contents/Info.plist" >/dev/null
  codesign --force --sign - --timestamp=none "$app"
  codesign --verify --strict "$app"
fi
echo "$app"
