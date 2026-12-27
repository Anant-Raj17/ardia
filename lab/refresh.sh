#!/usr/bin/env bash
set -u
mkdir -p proof; Z="python3 scripts/engine/series-zero-fuzz.py"; O=chromium-viz-keep-undrawn-frames.patch; T=$(mktemp -d)
cp engine/patches/series $T/series; cp engine/patches/$O $T/; ours_off() { grep -v $O $T/series > engine/patches/series; rm -f engine/patches/$O; }; ours_on() { cp $T/series engine/patches/series; cp $T/$O engine/patches/; }
ours_off
$Z --platform all --offsets warn --keep $T/old >$T/1 2>&1; echo "before refresh (offsets allowed) exit $?"; tail -3 $T/1
$Z --platform all --refresh-offsets >$T/2 2>&1; echo "refresh exit $?"; tail -12 $T/2
$Z --platform all --keep $T/new >$T/3 2>&1; echo "strict after refresh, without our patch: exit $?"; tail -3 $T/3
echo "files kept: $(find $T/old -type f | wc -l)"; diff -rq $T/old $T/new && echo "SAME SOURCE before and after the refresh"
ours_on; git diff --stat -- engine; for p in tab-drag hosted-pointer-lock; do cp engine/patches/chromium-linux-wayland-$p.patch proof/; done
echo "== full series, base filled in from Chromium's tag"
C=320e043c27115e490236803d38a3bac84239eff5; ls -R ~/.cache/ardia/series-base | head -20
for p in linux mac; do a=$(find ~/.cache/ardia/series-base -name "*-$p-*.tar.xz" | head -1); mkdir -p $T/base-$p; tar -xJf "$a" -C $T/base-$p; ls -a $T/base-$p | head -8
 for i in 1 2 3; do $Z --platform $p --base $T/base-$p >$T/f-$p 2>&1; rc=$?; m=$(grep -oE "^error: [^ ]+ \(changed" $T/f-$p | awk '{print $2}' | sort -u); [ -n "$m" ] || break
  for f in $m; do (mkdir -p "$T/base-$p/$(dirname $f)"; curl -fsS --retry 3 -o "$T/base-$p/$f" "https://raw.githubusercontent.com/chromium/chromium/$C/$f") & done; wait; done
 echo "$p full series exit $rc"; grep -E "viz-keep|^FAIL|^error" $T/f-$p | head; tail -3 $T/f-$p; done
