#!/usr/bin/env bash
# Builds target/Mukavva.app and a zip of it. Runs on macOS only.
set -euo pipefail
cd "$(dirname "$0")/.."

bundle/fetch-sparkle.sh
(cd ../.. && npm run build:macos-core)
cargo build --release --locked

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=target/Mukavva.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/hurriyet "$app/Contents/MacOS/"
sed "s/__VERSION__/$version/g" bundle/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

sparkle="$app/Contents/Frameworks/Sparkle.framework"
mkdir -p "$app/Contents/Frameworks" "$app/Contents/Resources"
cp bundle/AppIcon.icns "$app/Contents/Resources/"
ditto target/sparkle/Sparkle.framework "$sparkle"
cp target/sparkle/LICENSE "$app/Contents/Resources/Sparkle-LICENSE.txt"
# Only sandboxed apps need these.
rm -rf "$sparkle/XPCServices" "$sparkle/Versions/B/XPCServices"

codesign --force --sign - "$sparkle/Versions/B/Autoupdate"
codesign --force --sign - "$sparkle/Versions/B/Updater.app"
codesign --force --sign - "$sparkle"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" target/Mukavva-macos-arm64.zip
