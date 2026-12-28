#!/usr/bin/env bash
# Opens or updates the pull request that releases a version: it sets the date,
# and shows the notes and the picture for approval. Runs in the Release workflow.
# Usage: propose.sh <version>
set -euo pipefail
version=$1
branch="surum/$version"
bundle=$(cd "$(dirname "$0")" && pwd)
news="$bundle/../src/news.rs"
picture="apps/macos/bundle/releases/$version.png"
main=$(git rev-parse HEAD)

months=(Ocak Şubat Mart Nisan Mayıs Haziran Temmuz Ağustos Eylül Ekim Kasım Aralık)
export TZ=Europe/Istanbul
today="$(date +%-d) ${months[$(($(date +%-m) - 1))]} $(date +%Y)"
sed -i "s/\"$version\": \"Hazırlanıyor\"/\"$version\": \"$today\"/" "$news"
rustfmt --edition 2024 "$news"

git switch -c "$branch"
git -c user.name='github-actions[bot]' \
  -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
  commit -am "chore: Mukavva $version sürümünü yayınla"
git push --force origin "$branch"

body=$(mktemp)
{
  echo "Birleştirince Mukavva $version derlenir, test edilir, imzalanır ve yayınlanır. Beklemek istersen açık bırak: \`main\` değiştikçe kendini yeniler."
  echo
  echo "![Mukavva $version](https://raw.githubusercontent.com/$GITHUB_REPOSITORY/$main/$picture)"
  echo
  cat "$bundle/releases/$version.md"
} > "$body"
title="Mukavva $version sürümünü yayınla"
number=$(gh pr list --head "$branch" --state open --json number -q '.[0].number')
if [ -n "$number" ]; then
  gh pr edit "$number" --title "$title" --body-file "$body"
else
  gh pr create --base main --head "$branch" --title "$title" --body-file "$body"
fi
