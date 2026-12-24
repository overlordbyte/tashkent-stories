#!/bin/bash
# Puts the version written in windows/Cargo.toml on GitHub as a release; games that are open then offer it to their players.
# The words that players read come from windows/YANGI.md, one new thing on each line.
# usage, after pushing the code: windows/tools/release.sh path/to/toshkent.exe
set -euo pipefail
exe=$1 repo=overlordbyte/toshkent-game here=$(cd "$(dirname "$0")/.." && pwd)
notes=$(cat "$here/YANGI.md")
v=$(sed -n '/workspace.package/,/^$/s/^version = "\(.*\)"/\1/p' "$here/Cargo.toml")
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "no version in Cargo.toml"; exit 1; }
grep -aqF "toshkent-release-$v" "$exe" || { echo "$exe is not version $v: build it again"; exit 1; }
grep -aqF "127.0.0.1:8099" "$exe" && { echo "$exe was built for trying updates out"; exit 1; }
git -C "$here" fetch -q origin main
commit=$(git -C "$here" rev-parse HEAD)
git -C "$here" merge-base --is-ancestor "$commit" origin/main || { echo "push the code first"; exit 1; }
if gh api "repos/$repo/git/ref/tags/v$v" >/dev/null 2>&1; then echo "v$v is already out: raise the version in Cargo.toml"; exit 1; fi

# a draft is not seen by anybody: it is shown only when the file is there and whole
id=$(gh api "repos/$repo/releases" -f tag_name="v$v" -f target_commitish="$commit" -f name="GTA in Taşkent $v (Windows)" -f body="$notes" -F draft=true --jq .id)
sum=sha256:$(sha256sum "$exe" | cut -d' ' -f1)
got=$(gh api "https://uploads.github.com/repos/$repo/releases/$id/assets?name=GTA-in-Tashkent.exe" -H "Content-Type: application/vnd.microsoft.portable-executable" --input "$exe" --jq .digest)
[[ $got == "$sum" ]] || { echo "GitHub has another file ($got, not $sum); the draft $id stays hidden"; exit 1; }
gh api -X PATCH "repos/$repo/releases/$id" -F draft=false -f make_latest=true --jq .html_url
