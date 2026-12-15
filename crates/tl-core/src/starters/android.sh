#!/usr/bin/env bash
# Threadline journey command for an Android app on an emulator or device (adb).
# Run from the repository root: bash threadline/journeys/android.sh
# Needs adb (Android SDK platform-tools) and a running emulator or device with the app installed.
# With more than one connected, set ANDROID_SERIAL to the one to use.
#
# Threadline sets THREADLINE_RUN_DIR, THREADLINE_SCREEN and THREADLINE_JOURNEYS, and ANDROID_SERIAL when the
# repository's map runs on Android. The device goes into manifest.json, so the run panel shows its screen as video.
# Each step leaves a screenshot and a line in manifest.json in that folder.

set -u

PACKAGE="${THREADLINE_PACKAGE:-__PACKAGE__}"
SCHEME="${THREADLINE_SCHEME:-__SCHEME__}"
RUN_DIR="${THREADLINE_RUN_DIR:-$(mktemp -d)}"
SCREEN="${THREADLINE_SCREEN:-}"
STEP_TIMEOUT="${THREADLINE_STEP_TIMEOUT:-60}"
mkdir -p "$RUN_DIR"
SERIAL="${ANDROID_SERIAL:-$(adb get-serialno 2>/dev/null | tr -d '\r')}"
case "$SERIAL" in ""|unknown) SERIAL="" ;; *) export ANDROID_SERIAL="$SERIAL" ;; esac

# Steps per journey, by the journey's name in threadline/map.json. Each line is
#   step "name" <command>     run a command, then take a screenshot
# Commands: tap X Y (pixels), type_text "text", key BACK, open_route /path, pause SECONDS.
journey_steps() {
  case "$1" in
    # "Adds a todo")
    #   step "Opens the form" tap 540 2100
    #   step "Types a todo" type_text "Buy milk"
    #   ;;
    *) ;;
  esac
}

json() { printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' | tr '\n\t' '  '; }

ROUTE=$(python3 - "$SCREEN" <<'PY' 2>/dev/null
import json, sys
try:
    m = json.load(open("threadline/map.json"))
except Exception:
    sys.exit()
for a in m.get("areas", []):
    for s in a.get("screens", []):
        if s.get("id") == sys.argv[1]:
            print(s.get("route", ""))
PY
)

STEPS=""
COUNT=0
FAILED=0
JOURNEY=""

write_manifest() {
  printf '{"target":"Android"%s,"steps":[%s]}\n' "${SERIAL:+,\"device\":\"$(json "$SERIAL")\"}" "$STEPS" > "$RUN_DIR/manifest.json"
}

tap() { adb shell input tap "$1" "$2"; }
type_text() { adb shell input text "$(printf '%s' "$1" | sed 's/ /%s/g')"; }
key() { adb shell input keyevent "KEYCODE_$1"; }
pause() { sleep "$1"; }
open_route() {
  [ -n "$SCHEME" ] || { echo "Set THREADLINE_SCHEME to open routes." >&2; return 1; }
  adb shell am start -W -a android.intent.action.VIEW -d "$SCHEME://${1#/}" "$PACKAGE" >/dev/null
}

limit() {
  local secs="$1" waited=0 pid; shift
  "$@" & pid=$!
  while kill -0 "$pid" 2>/dev/null; do
    if [ "$waited" -ge "$secs" ]; then
      pkill -P "$pid" 2>/dev/null; kill "$pid" 2>/dev/null
      echo "Gave up after ${secs}s."
      return 124
    fi
    sleep 1; waited=$((waited + 1))
  done
  wait "$pid"
}

step() {
  local name="$1"; shift
  local status="pass" detail="" began=$(date +%s)
  if [ "$JOURNEY_BROKEN" = 1 ]; then
    STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"$(json "$name")\",\"status\":\"skip\"}"
    write_manifest; return
  fi
  if [ "$#" -gt 0 ]; then
    local out
    if ! out=$(limit "$STEP_TIMEOUT" "$@" 2>&1); then status="fail"; detail="$out"; FAILED=1; JOURNEY_BROKEN=1; fi
  fi
  sleep 1
  COUNT=$((COUNT + 1))
  local file; file=$(printf '%02d.png' "$COUNT")
  adb exec-out screencap -p > "$RUN_DIR/$file" 2>/dev/null && [ -s "$RUN_DIR/$file" ] || file=""
  local ms=$(( ($(date +%s) - began) * 1000 ))
  STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"$(json "$name")\",\"status\":\"$status\",\"detail\":\"$(json "$detail")\",\"ms\":$ms${file:+,\"screenshot\":\"$file\"}}"
  write_manifest
}

launch() {
  [ -n "$PACKAGE" ] || { echo "Set THREADLINE_PACKAGE to the app's package name."; return 1; }
  adb shell am force-stop "$PACKAGE"
  local main
  main=$(adb shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$PACKAGE" | tr -d '\r' | tail -n 1)
  case "$main" in */*) ;; *) echo "Couldn't find $PACKAGE. Is it installed?"; return 1 ;; esac
  adb shell am start -W -n "$main" >/dev/null
  if [ -n "$SCHEME" ] && [ -n "$ROUTE" ] && [ "$ROUTE" != "/" ]; then sleep 2; open_route "$ROUTE"; fi
}

IFS=',' read -r -a NAMES <<< "${THREADLINE_JOURNEYS:-}"
[ "${#NAMES[@]}" -gt 0 ] || NAMES=("${SCREEN:-App}")
for JOURNEY in "${NAMES[@]}"; do
  JOURNEY_BROKEN=0
  step "Opens ${ROUTE:-the app}" launch
  journey_steps "$JOURNEY"
done

write_manifest
exit "$FAILED"
