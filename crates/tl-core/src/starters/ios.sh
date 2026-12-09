#!/usr/bin/env bash
# Threadline journey command for an iOS app in the Simulator (xcrun simctl; idb for taps).
# Run from the repository root: bash threadline/journeys/ios.sh
# Needs Xcode with a booted simulator that has the app installed. Taps need idb:
#   brew install facebook/fb/idb-companion && pip3 install fb-idb
# With more than one simulator booted, set THREADLINE_DEVICE to the one to use.
#
# Threadline sets THREADLINE_RUN_DIR, THREADLINE_SCREEN and THREADLINE_JOURNEYS.
# Each step leaves a screenshot and a line in manifest.json in that folder.

set -u

BUNDLE_ID="${THREADLINE_BUNDLE_ID:-__BUNDLE_ID__}"
SCHEME="${THREADLINE_SCHEME:-__SCHEME__}"
DEVICE="${THREADLINE_DEVICE:-booted}"
RUN_DIR="${THREADLINE_RUN_DIR:-$(mktemp -d)}"
SCREEN="${THREADLINE_SCREEN:-}"
STEP_TIMEOUT="${THREADLINE_STEP_TIMEOUT:-60}"
mkdir -p "$RUN_DIR"

# Steps per journey, by the journey's name in threadline/map.json. Each line is
#   step "name" <command>     run a command, then take a screenshot
# Commands: tap X Y (points), type_text "text", open_route /path, pause SECONDS.
journey_steps() {
  case "$1" in
    # "Adds a todo")
    #   step "Opens the form" tap 200 740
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
  printf '{"target":"iOS Simulator","steps":[%s]}\n' "$STEPS" > "$RUN_DIR/manifest.json"
}

idb_ui() {
  command -v idb >/dev/null || { echo "idb isn't installed, so taps can't run." >&2; return 1; }
  if [ "$DEVICE" = booted ]; then idb ui "$@"; else idb ui "$@" --udid "$DEVICE"; fi
}
tap() { idb_ui tap "$1" "$2"; }
type_text() { idb_ui text "$1"; }
pause() { sleep "$1"; }
open_route() {
  [ -n "$SCHEME" ] || { echo "Set THREADLINE_SCHEME to open routes." >&2; return 1; }
  xcrun simctl openurl "$DEVICE" "$SCHEME://${1#/}"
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
  xcrun simctl io "$DEVICE" screenshot "$RUN_DIR/$file" >/dev/null 2>&1 || file=""
  local ms=$(( ($(date +%s) - began) * 1000 ))
  STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"$(json "$name")\",\"status\":\"$status\",\"detail\":\"$(json "$detail")\",\"ms\":$ms${file:+,\"screenshot\":\"$file\"}}"
  write_manifest
}

launch() {
  [ -n "$BUNDLE_ID" ] || { echo "Set THREADLINE_BUNDLE_ID to the app's bundle id."; return 1; }
  xcrun simctl terminate "$DEVICE" "$BUNDLE_ID" >/dev/null 2>&1
  xcrun simctl launch "$DEVICE" "$BUNDLE_ID" >/dev/null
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
