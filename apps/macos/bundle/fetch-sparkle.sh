#!/usr/bin/env bash
# Downloads the pinned Sparkle release into target/sparkle.
set -euo pipefail
cd "$(dirname "$0")/.."

version=2.11.1
sha256=d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98

dir=target/sparkle
[ "$(cat "$dir/.version" 2>/dev/null)" = "$version" ] && exit 0
rm -rf "$dir"
mkdir -p "$dir"
curl -fsSL -o "$dir/sparkle.tar.xz" \
  "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz"
echo "$sha256  $dir/sparkle.tar.xz" | shasum -a 256 -c -
tar -xJf "$dir/sparkle.tar.xz" -C "$dir"
rm "$dir/sparkle.tar.xz"
echo "$version" > "$dir/.version"
