#!/bin/bash
# Opens the game from its disk image on a Mac and plays a little by itself: pictures of the screen and the journals go to a folder.
# Fails if the game stops, does not show the city, or writes xato.txt.
# usage: windows/tools/mac-try.sh Tashkent-Stories.dmg FOLDER [arm64 or x86_64]
set -uo pipefail
dmg=$1 to=$2 arch=${3:-$(uname -m)}
mkdir -p "$to"
own="$HOME/Library/Application Support/Tashkent Stories" disk=$(mktemp -d) app="$HOME/Applications/Tashkent Stories.app"
hdiutil attach -nobrowse -readonly -mountpoint "$disk" "$dmg" >/dev/null || exit 1
mkdir -p "$HOME/Applications"; rm -rf "$app"
ditto "$disk/Tashkent Stories.app" "$app"; hdiutil detach -force "$disk" >/dev/null
lipo -archs "$app/Contents/MacOS/Tashkent Stories"
bad=0
play() { # name, seconds, choices of the game
  local name=$1 long=$2; shift 2
  echo "== $name"
  rm -f "$own/xato.txt" "$own/jurnal.txt"
  arch "-$arch" "$app/Contents/MacOS/Tashkent Stories" "$@" >"$to/$name.out" 2>&1 & local pid=$!
  # the city must be there first
  local n=0
  until grep -q "the city is shown" "$own/jurnal.txt" 2>/dev/null || ! kill -0 $pid 2>/dev/null || [ $n -ge 240 ]; do sleep 1; n=$((n + 1)); done
  echo "shown after $n s"
  for i in 1 2 3; do sleep $((long / 3)); screencapture -x -t jpg "$to/$name-$i.jpg"; done
  ps -o %cpu=,rss= -p $pid
  if ! kill -0 $pid 2>/dev/null; then echo "$name: the game stopped"; bad=1; fi
  kill $pid 2>/dev/null; wait $pid 2>/dev/null
  cp "$own/jurnal.txt" "$to/$name.txt"
  grep -q "the city is shown" "$to/$name.txt" || { echo "$name: no city"; bad=1; }
  if [ -f "$own/xato.txt" ]; then cat "$own/xato.txt"; cp "$own/xato.txt" "$to/$name-xato.txt"; bad=1; fi
  grep -E "WARN|ERROR|AdapterInfo|pressed" "$to/$name.txt" | cut -c1-600 | sort | uniq -c | sort -rn | head -20
}
play yurish 30 --alone --window 1280x720 --quality 1 --stats --hour 12 --rain 0 --walk "0:0,1,1"
[ "$arch" = "$(uname -m)" ] || exit $bad
play mashina 30 --alone --window 1280x720 --quality 2 --stats --hour 17 --car arslon --cruise 60 --walk "2:own"
play tun 24 --alone --window 1280x720 --quality 1 --stats --hour 22 --rain 0.9 --fight "2:arm,3 3:aim 4:fire 9:rest"
play metro 24 --alone --window 1280x720 --quality 1 --tour 5,0,0
play tarmoq 18 --host --name Mac
# as a player opens it, on the whole screen
rm -f "$own/xato.txt" "$own/settings.json"
open -n "$app"; sleep 45; screencapture -x -t jpg "$to/menyu.jpg"
# Cmd+F leaves the whole screen; only a picture, some Macs do not let a script press keys
osascript -e 'tell application "System Events" to keystroke "f" using command down' || true
sleep 5; screencapture -x -t jpg "$to/menyu-oyna.jpg"
cp "$own/jurnal.txt" "$to/menyu.txt"
pgrep -f "Contents/MacOS/Tashkent Stories" >/dev/null || { echo "menu: the game stopped"; bad=1; }
pkill -f "Contents/MacOS/Tashkent Stories"
[ ! -f "$own/xato.txt" ] || { cat "$own/xato.txt"; bad=1; }
exit $bad
