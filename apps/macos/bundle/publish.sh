#!/usr/bin/env bash
# Publishes an update that the Sign workflow built, so that installed apps get it.
# Needs bundle/releases/<version>.md and .png for the page of the release.
# Usage: publish.sh <folder with the zip and appcast.xml>
set -euo pipefail
repo=batikankutluer/mukavva
name=Mukavva-macos-arm64.zip
bundle=$(cd "$(dirname "$0")" && pwd)

version=$(unzip -p "$1/$name" Mukavva.app/Contents/Info.plist | tr -d '\n' |
  sed -n 's/.*<key>CFBundleVersion<\/key>[[:space:]]*<string>\([^<]*\)<.*/\1/p')
notes="$bundle/releases/$version.md"
picture="$bundle/releases/$version.png"
test -f "$notes" && test -f "$picture"
grep -q "<sparkle:version>$version</sparkle:version>" "$1/appcast.xml"
if grep -q "\"$version\": \"Hazırlanıyor\"" "$bundle/../src/news.rs"; then
  echo "Set the date of $version in src/news.rs first" >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$1/$name" "$1/appcast.xml" "$work/"
cp "$picture" "$work/mukavva-$version.png"
files="https://github.com/$repo/releases/download/v$version"
{
  printf '![Mukavva %s](%s/mukavva-%s.png)\n\n' "$version" "$files" "$version"
  cat "$notes"
} > "$work/notes.md"
gh release create "v$version" "$work/$name" "$work/appcast.xml" "$work/mukavva-$version.png" \
  --target "$(git rev-parse HEAD)" --repo "$repo" --title "Mukavva $version" --notes-file "$work/notes.md"
