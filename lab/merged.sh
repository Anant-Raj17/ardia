#!/usr/bin/env bash
python3 scripts/engine/series-zero-fuzz.py --platform all >/tmp/z 2>&1; rc=$?; echo "zero-fuzz on the merge: exit $rc"; grep -E "viz-keep|^FAIL|^error|STALE|^OK" /tmp/z; exit $rc
