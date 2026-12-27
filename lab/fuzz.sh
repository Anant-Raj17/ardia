#!/usr/bin/env bash
python3 scripts/engine/series-zero-fuzz.py --platform all >/tmp/zf 2>&1; echo "branch exit $?"; grep -vE "^ok|^OK" /tmp/zf | tail -60
git show origin/main:engine/patches/series > /dev/null 2>&1 && { grep -v chromium-viz-keep-undrawn-frames.patch engine/patches/series > /tmp/s; cp /tmp/s engine/patches/series; rm engine/patches/chromium-viz-keep-undrawn-frames.patch; }; python3 scripts/engine/series-zero-fuzz.py --platform all >/tmp/zf2 2>&1; echo "without our patch exit $?"; tail -15 /tmp/zf2
