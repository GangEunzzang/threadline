#!/usr/bin/env bash
# Threadline journey command for a mobile app, using Maestro (https://maestro.mobile.dev).
# Run from the repository root: bash threadline/journeys/maestro.sh
# Needs the Maestro CLI and a running simulator or emulator with the app installed.
# Not run on a device by Threadline yet. Check it once on your machine.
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
    LABEL=$(printf '%s' "${ROUTE#/}" | tr '/' ' ')
    printf -- '- takeScreenshot: "01 Opens %s"\n' "${LABEL:-the app}"
  } > "$FLOW"
fi

OUT=$(cd "$RUN_DIR" && maestro test "$FLOW" 2>&1)
CODE=$?

STEPS=""
LAST=""
while IFS= read -r shot; do
  [ -n "$shot" ] || continue
  file="${shot#"$RUN_DIR"/}"
  name=$(basename "$shot" .png | sed -E 's/^[0-9]+[ _-]*//')
  LAST="$file"
  STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"$(json "$name")\",\"status\":\"pass\",\"screenshot\":\"$(json "$file")\"}"
done < <(find "$RUN_DIR" -name '*.png' | sort)

if [ "$CODE" != 0 ]; then
  DETAIL=$(printf '%s' "$OUT" | tail -n 5)
  STEPS="$STEPS${STEPS:+,}{\"journey\":\"$(json "$JOURNEY")\",\"name\":\"Finishes the flow\",\"status\":\"fail\",\"detail\":\"$(json "$DETAIL")\"${LAST:+,\"screenshot\":\"$(json "$LAST")\"}}"
fi

printf '{"target":"Maestro","steps":[%s]}\n' "$STEPS" > "$RUN_DIR/manifest.json"
exit "$CODE"
