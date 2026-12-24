#!/usr/bin/env bash
# Builds and signs Threadline.app from this checkout. The app remembers the commit it is made from and carries the last release's version.
set -euo pipefail
cd "$(dirname "$0")/.."

export THREADLINE_SOURCE_DIR="$PWD"
THREADLINE_SOURCE_COMMIT="$(git rev-parse HEAD)"
export THREADLINE_SOURCE_COMMIT

args=(--bundles app)
if tag="$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null)"; then
  THREADLINE_SOURCE_AHEAD="$(git rev-list --count "$tag..HEAD")"
  export THREADLINE_SOURCE_AHEAD THREADLINE_VERSION="${tag#v}"
  args+=(--config "{\"version\":\"${tag#v}\"}")
fi

pnpm --filter @threadline/desktop tauri build "${args[@]}"
scripts/local-signing.sh sign target/release/bundle/macos/Threadline.app
