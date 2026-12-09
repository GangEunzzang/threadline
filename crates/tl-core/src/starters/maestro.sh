#!/usr/bin/env bash
# Threadline journey command for a mobile app, using Maestro (https://maestro.mobile.dev).
# Run from the repository root: bash threadline/journeys/maestro.sh
# Needs the Maestro CLI and a running simulator or emulator with the app installed.
# With more than one device connected, set ANDROID_SERIAL (Android) for Maestro to pick.
#
# A screen with a flow in threadline/journeys/maestro/<screen id>.yaml runs that flow.
# Every takeScreenshot in it becomes a step, named after the screenshot:
#   appId: com.example.app
#   ---
#   - launchApp
#   - takeScreenshot: 01 Opens the app
#   - tapOn: "Add"
#   - takeScreenshot: 02 Adds a todo
# Other screens launch the app, open their route and take one screenshot.

set -u

APP_ID="${THREADLINE_APP_ID:-__APP_ID__}"
SCHEME="${THREADLINE_SCHEME:-__SCHEME__}"
RUN_DIR="${THREADLINE_RUN_DIR:-$(mktemp -d)}"
SCREEN="${THREADLINE_SCREEN:-app}"
JOURNEY="${THREADLINE_JOURNEYS%%,*}"
JOURNEY="${JOURNEY:-$SCREEN}"
FLOW="$PWD/threadline/journeys/maestro/$SCREEN.yaml"
mkdir -p "$RUN_DIR"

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

if [ ! -f "$FLOW" ]; then
  if [ -z "$APP_ID" ]; then
    printf '{"steps":[{"journey":"%s","name":"Starts the app","status":"fail","detail":"Set THREADLINE_APP_ID to the bundle id or package name."}]}\n' "$(json "$JOURNEY")" > "$RUN_DIR/manifest.json"
    exit 1
  fi
  FLOW="$RUN_DIR/flow.yaml"
  {
    printf 'appId: %s\n---\n- launchApp\n' "$APP_ID"
    if [ -n "$SCHEME" ] && [ -n "$ROUTE" ] && [ "$ROUTE" != "/" ]; then printf -- '- openLink: "%s://%s"\n' "$SCHEME" "${ROUTE#/}"; fi
    printf -- '- waitForAnimationToEnd\n'
    LABEL=$(printf '%s' "${ROUTE#/}" | tr '/' ' ')
    printf -- '- takeScreenshot: "01 Opens %s"\n' "${LABEL:-the app}"
  } > "$FLOW"
fi

# Maestro 1.x saves screenshots in the working folder; 2.x under --test-output-dir/<time>/<flow>/takeScreenshot/.
OUTPUT_DIR="$RUN_DIR/maestro"
if maestro test --help 2>&1 | grep -q -- '--test-output-dir'; then
  OUT=$(cd "$RUN_DIR" && maestro test --test-output-dir "$OUTPUT_DIR" "$FLOW" 2>&1)
else
  OUT=$(cd "$RUN_DIR" && maestro test "$FLOW" 2>&1)
fi
CODE=$?

STEPS=""
LAST=""
FAILED_SHOT=""
while IFS=$'\t' read -r _ shot; do
  [ -n "$shot" ] || continue
  file="${shot#"$RUN_DIR"/}"
  # Only takeScreenshot files are steps; Maestro's other captures show where a flow failed.
  case "$file" in
    maestro/*/takeScreenshot/*) ;;
    maestro/*|*/*|screenshot-*) FAILED_SHOT="$file"; continue ;;
  esac
  name=$(basename "$shot" .png | sed -E 's/^[0-9]+[ _-]*//')
  LAST="$file"
  STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"$(json "$name")\",\"status\":\"pass\",\"screenshot\":\"$(json "$file")\"}"
done < <(find "$RUN_DIR" -name '*.png' | while IFS= read -r f; do printf '%s\t%s\n' "$(basename "$f")" "$f"; done | sort)

if [ "$CODE" != 0 ]; then
  DETAIL=$(printf '%s' "$OUT" | grep -E 'FAILED|not found|Assertion|Error' | grep -vE '[│╭╰─]' | head -n 3)
  [ -n "$DETAIL" ] || DETAIL=$(printf '%s' "$OUT" | grep -vE '^[[:space:]]*$|[│╭╰─]' | tail -n 5)
  SHOT="${FAILED_SHOT:-$LAST}"
  STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"Finishes the flow\",\"status\":\"fail\",\"detail\":\"$(json "$DETAIL")\"${SHOT:+,\"screenshot\":\"$(json "$SHOT")\"}}"
fi

printf '{"target":"Maestro","steps":[%s]}\n' "$STEPS" > "$RUN_DIR/manifest.json"
exit "$CODE"
