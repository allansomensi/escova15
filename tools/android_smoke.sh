#!/usr/bin/env bash
# Installs an APK on the running emulator (or phone), starts the game and checks that it
# stands and that a screen reader finds its first screen: uiautomator sees the game through
# the same nodes TalkBack does (GameReader.java).
#
#     tools/android_smoke.sh dist-android/escova15.apk [folder for the screenshots]
set -euo pipefail

apk=$1
out=${2:-.}
app=app.escova15
mkdir -p "$out"

# The first window dump turns accessibility on, and the game then sends what it shows: a few
# tries. Leaves the dump in $out/window.xml.
reads() {
  for _ in $(seq 1 30); do
    if ! adb shell pidof "$app" > /dev/null; then
      echo "::error::The game is not running"
      return 1
    fi
    adb shell uiautomator dump /sdcard/window.xml > /dev/null 2>&1 || true
    adb exec-out cat /sdcard/window.xml > "$out/window.xml" 2> /dev/null || true
    if grep -q "$1" "$out/window.xml"; then
      echo "Found: $1"
      return 0
    fi
    sleep 3
  done
  echo "::error::The screen reader does not find: $1"
  grep -o 'text="[^"]*" \|content-desc="[^"]*"' "$out/window.xml" | sort -u | head -40 || true
  return 1
}

# Taps the middle of the thing described as $1.
tap() {
  python3 - "$out/window.xml" "$1" <<'PY' | xargs adb shell input tap
import re, sys
import xml.etree.ElementTree as ET
for node in ET.parse(sys.argv[1]).iter("node"):
    if sys.argv[2] in (node.get("content-desc"), node.get("text")):
        x0, y0, x1, y1 = map(int, re.findall(r"\d+", node.get("bounds")))
        print((x0 + x1) // 2, (y0 + y1) // 2)
        break
else:
    sys.exit(f"nothing is called {sys.argv[2]}")
PY
}

check() {
  if ! "$@"; then
    adb exec-out screencap -p > "$out/failed.png" || true
    adb logcat -d -b crash | tail -80
    adb logcat -d -b main,system | grep -i "escova\|quad\|am_\|ActivityTaskManager\|DEBUG" | tail -80
    exit 1
  fi
}

# (the system's own "Viewing full screen" notice would cover the game)
adb shell settings put secure immersive_mode_confirmations confirmed
adb install -r "$apk"
adb logcat -c
# (a device that has just started is still busy with itself)
sleep 15
adb shell monkey -p "$app" -c android.intent.category.LAUNCHER 1 > /dev/null
for _ in $(seq 1 30); do
  adb shell pidof "$app" > /dev/null && break
  sleep 1
done
check reads "Português"
adb exec-out screencap -p > "$out/1-language.png"
tap "Português"
check reads "Texto maior\|Alto contraste\|Bem-vind"
adb exec-out screencap -p > "$out/2-next.png"
echo "On the next screen:"
grep -o ' text="[^"]\+"\|content-desc="[^"]\+"' "$out/window.xml" | sort -u | head -40
# to the background and back
adb shell input keyevent HOME
sleep 3
adb shell monkey -p "$app" -c android.intent.category.LAUNCHER 1 > /dev/null
sleep 5
check adb shell pidof "$app"
if adb logcat -d | grep -E "FATAL EXCEPTION|Fatal signal"; then
  echo "::error::The game crashed"
  exit 1
fi
echo "The game stands."
