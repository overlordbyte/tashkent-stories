#!/bin/bash
# Puts the version written in windows/Cargo.toml on GitHub as a release; games that are open then offer it to their players.
# The words that players read come from windows/YANGI.md, one new thing on each line.
# usage, after pushing the code: windows/tools/release.sh path/to/toshkent.exe
set -euo pipefail
exe=$1 repo=${GITHUB_REPOSITORY:-overlordbyte/tashkent-stories} here=$(cd "$(dirname "$0")/.." && pwd)
v=$(sed -n '/workspace.package/,/^$/s/^version = "\(.*\)"/\1/p' "$here/Cargo.toml")
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "no version in Cargo.toml"; exit 1; }
grep -aqF "toshkent-release-$v" "$exe" || { echo "$exe is not version $v: build it again"; exit 1; }
grep -aqF "127.0.0.1:8099" "$exe" && { echo "$exe was built for trying updates out"; exit 1; }
git -C "$here" fetch -q origin main
commit=$(git -C "$here" rev-parse HEAD)
git -C "$here" merge-base --is-ancestor "$commit" origin/main || { echo "push the code first"; exit 1; }
if gh api "repos/$repo/git/ref/tags/v$v" >/dev/null 2>&1; then echo "v$v is already out: raise the version in Cargo.toml"; exit 1; fi

# gh keeps the release hidden until the file is there
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
cp "$exe" "$dir/Tashkent-Stories.exe"
gh release create "v$v" "$dir/Tashkent-Stories.exe" --repo "$repo" --target "$commit" --title "Tashkent Stories $v (Windows)" --notes-file "$here/YANGI.md" --latest
sum=sha256:$(sha256sum "$exe" | cut -d' ' -f1)
got=$(gh api "repos/$repo/releases/tags/v$v" --jq '.assets[0].digest')
[[ $got == "$sum" ]] || { echo "GitHub has another file: $got, not $sum. Take the release v$v back"; exit 1; }
echo "v$v is out: https://github.com/$repo/releases/tag/v$v"
