#!/bin/bash
# Makes the Mac app and the disk image that players download, on a Mac. The packs of tools/pack.mjs must lie in windows/assets.
# usage: windows/tools/mac-app.sh OUTPUT.dmg PROGRAM [PROGRAM for the other processor]
set -euo pipefail
out=$1; shift
here=$(cd "$(dirname "$0")/.." && pwd)
v=$(sed -n '/workspace.package/,/^$/s/^version = "\(.*\)"/\1/p' "$here/Cargo.toml")
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "no version in Cargo.toml"; exit 1; }
for p in "$@"; do
  grep -aqF "toshkent-release-$v" "$p" || { echo "$p is not version $v: build it again"; exit 1; }
  if grep -aqF "127.0.0.1:8099" "$p"; then echo "$p was built for trying updates out"; exit 1; fi
done
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
app="$dir/disk/Tashkent Stories.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources" "$dir/i.iconset"
lipo -create "$@" -output "$app/MacOS/Tashkent Stories"
chmod 755 "$app/MacOS/Tashkent Stories" # a file that came through GitHub's store has lost this
for n in city cars people arms metro police medics; do
  [ -s "$here/assets/$n.pak" ] || { echo "$n.pak is missing: run tools/pack.mjs"; exit 1; }
  cp "$here/assets/$n.pak" "$app/Resources/"
done
sips -s format png "$here/assets/icon.ico" --out "$dir/icon.png" >/dev/null
for s in 16 32 128 256; do
  sips -z $s $s "$dir/icon.png" --out "$dir/i.iconset/icon_${s}x$s.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) "$dir/icon.png" --out "$dir/i.iconset/icon_${s}x$s@2x.png" >/dev/null
done
iconutil -c icns "$dir/i.iconset" -o "$app/Resources/icon.icns"
cat > "$app/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Tashkent Stories</string>
<key>CFBundleDisplayName</key><string>Tashkent Stories</string>
<key>CFBundleIdentifier</key><string>com.github.overlordbyte.tashkent-stories</string>
<key>CFBundleExecutable</key><string>Tashkent Stories</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$v</string>
<key>CFBundleVersion</key><string>$v</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.games</string>
<key>LSSupportsGameMode</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Doʻstlar bilan ovozli gaplashish uchun (N tugmasi)</string>
<key>NSLocalNetworkUsageDescription</key><string>Bitta tarmoqdagi doʻstlar bilan oʻynash uchun</string>
</dict></plist>
P
plutil -lint "$app/Info.plist"
# without an Apple developer account: signed only by itself, which Apple's processors ask for
codesign --force --sign - "$dir/disk/Tashkent Stories.app"
codesign --verify --strict "$dir/disk/Tashkent Stories.app"
ln -s /Applications "$dir/disk/Applications"
rm -f "$out"
# the disk service of a busy Mac refuses now and then
for i in 1 2 3 4; do
  hdiutil create -volname "Tashkent Stories" -srcfolder "$dir/disk" -fs HFS+ -format UDZO "$out" && break
  [ $i -lt 4 ] || exit 1
  sleep 5
done
ls -l "$out"
