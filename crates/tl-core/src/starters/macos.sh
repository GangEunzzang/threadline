#!/usr/bin/env bash
# Threadline journey command for a macOS app, driven through accessibility with threadline-computer.
# Run from the repository root: bash threadline/journeys/macos.sh
# Needs the app built and installed, and Threadline allowed in System Settings → Privacy & Security
# → Accessibility and Screen Recording. Apps can't be driven while the Mac is locked.
#
# A screen with a script in threadline/journeys/macos/<screen id>.sh runs it. Every threadline-computer
# call in it becomes a step with the window's screenshot, named with --step:
#   threadline-computer open "$APP" --step "Opens the app"
#   threadline-computer click "$APP" "New Order" --step "Starts an order"
#   threadline-computer type "$APP" "SPRING10" --into "Coupon code" --step "Types the code"
#   threadline-computer tree "$APP"
# Other screens open the app and take one screenshot.

set -u

APP="${THREADLINE_APP:-__APP__}"
RUN_DIR="${THREADLINE_RUN_DIR:-$(mktemp -d)}"
SCREEN="${THREADLINE_SCREEN:-app}"
FLOW="$PWD/threadline/journeys/macos/$SCREEN.sh"
export THREADLINE_RUN_DIR="$RUN_DIR" APP
mkdir -p "$RUN_DIR"

if ! command -v threadline-computer >/dev/null 2>&1; then
  echo "threadline-computer isn't on PATH. Run this journey from Threadline." >&2
  exit 2
fi

if [ -f "$FLOW" ]; then
  bash "$FLOW"
else
  threadline-computer open "$APP" --step "Opens $APP"
  threadline-computer shot "$APP" --step "$SCREEN"
fi
status=$?

python3 - "$RUN_DIR" <<'PY'
import json, sys
path = sys.argv[1] + "/manifest.json"
try:
    m = json.load(open(path))
except Exception:
    sys.exit()
m["target"] = m.get("target") or "macOS"
json.dump(m, open(path, "w"), indent=2)
PY

exit $status
