#!/usr/bin/env bash
# Installs an old version of the built app and checks that it updates itself
# and keeps the documents. Uses its own signing key and a local server.
set -euo pipefail
cd "$(dirname "$0")/.."

work=$(mktemp -d)
bundle_id=com.batikankutluer.hurriyetarastirmalari
port=8765
plist=Contents/Info.plist
# Versions before 0.3.0 had this name, which an update does not change.
old="$work/installed/HurriyetArastirmalari.app"
new="$work/new/Mukavva.app"
export HURRIYET_DATA_DIR="$work/data"

node -e '
  const { privateKey, publicKey } = require("crypto").generateKeyPairSync("ed25519");
  const raw = (key, type) => key.export({ format: "der", type }).subarray(-32).toString("base64");
  console.log(raw(privateKey, "pkcs8"), raw(publicKey, "spki"));
' > "$work/keys"
read -r private public < "$work/keys"

make_app() { # path, version
  mkdir -p "$(dirname "$1")"
  ditto target/Mukavva.app "$1"
  plutil -replace CFBundleVersion -string "$2" "$1/$plist"
  plutil -replace CFBundleShortVersionString -string "$2" "$1/$plist"
  plutil -replace SUPublicEDKey -string "$public" "$1/$plist"
  plutil -replace SUFeedURL -string "http://localhost:$port/appcast.xml" "$1/$plist"
  plutil -replace NSAppTransportSecurity -json '{"NSAllowsArbitraryLoads":true}' "$1/$plist"
  codesign --force --sign - "$1"
}
version() { plutil -extract CFBundleVersion raw "$old/$plist"; }

make_app "$old" 0.0.1
make_app "$new" 999.0.0
mkdir "$work/feed"
ditto -c -k --keepParent "$new" "$work/feed/app.zip"
SPARKLE_PRIVATE_KEY="$private" node bundle/appcast.mjs "$work/feed/app.zip" \
  "http://localhost:$port/app.zip" > "$work/feed/appcast.xml"

python3 -m http.server "$port" --directory "$work/feed" > "$work/server.log" 2>&1 &
server=$!
trap 'kill $server; cat "$work/server.log"; log show --last 5m --style compact --predicate "subsystem CONTAINS \"sparkle\" OR process == \"Autoupdate\"" | tail -40' EXIT
curl -sf --retry 30 --retry-delay 1 --retry-connrefused -o /dev/null "http://localhost:$port/appcast.xml"

# An earlier check would delay the next one.
defaults delete "$bundle_id" 2>/dev/null || true
"$old/Contents/MacOS/hurriyet" &
app=$!
for _ in $(seq 60); do
  grep -q 'GET /app.zip' "$work/server.log" && break
  sleep 1
done
grep -q 'GET /app.zip' "$work/server.log"
sleep 15
test "$(version)" = 0.0.1

# While the database is locked, quitting must fail instead of losing the text.
python3 -c '
import sqlite3, sys, time
db = sqlite3.connect(sys.argv[1], isolation_level=None)
db.execute("BEGIN IMMEDIATE")
time.sleep(600)
' "$HURRIYET_DATA_DIR/library.db" &
lock=$!
sleep 2
# A new document starts in its title.
osascript -e 'tell application "System Events" to keystroke "deneme"'
osascript -e "tell application \"$old\" to quit" || true
sleep 3
kill -0 "$app"
kill "$lock"
sleep 12
osascript -e "tell application \"$old\" to quit"
wait "$app" || true
for _ in $(seq 60); do
  [ "$(version)" = 999.0.0 ] && break
  sleep 1
done
test "$(version)" = 999.0.0
codesign --verify --deep --strict "$old"

"$old/Contents/MacOS/hurriyet" &
app=$!
sleep 8
kill -0 "$app"
test "$(sqlite3 "$HURRIYET_DATA_DIR/library.db" "SELECT count(*) FROM documents WHERE title LIKE '%deneme%'")" = 1
kill "$app"
echo "Updated from 0.0.1 to $(version)"
