#!/bin/bash
set -euo pipefail
REPO=$(cd "$(dirname "$0")/../../../.." && pwd)
export FIXES_SCRATCH=${FIXES_SCRATCH:-$HOME/yukon-scratch/video-fixes}
export BEFORE_APP=${BEFORE_APP:-$FIXES_SCRATCH/before/Yukon.app}
export AFTER_APP=${AFTER_APP:-$FIXES_SCRATCH/after/Yukon.app}
mkdir -p "$FIXES_SCRATCH"
node "$REPO/apps/videos/scripts/fixes/sessions-0251n5.mjs" "$FIXES_SCRATCH"
[ $# -gt 0 ] || set -- n5player n5size n5switch n5newtab
exec node "$REPO/apps/videos/scripts/fixes/gpui-run.mjs" "$@"
