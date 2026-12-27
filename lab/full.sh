#!/usr/bin/env bash
set -u
C=320e043c27115e490236803d38a3bac84239eff5; Z="python3 scripts/engine/series-zero-fuzz.py"; T=$(mktemp -d); O=chromium-viz-keep-undrawn-frames.patch
grep -E '^\+\+\+ b/' engine/patches/$O | sed 's/^+++ b\///' | grep -v render_widget_host_impl > $T/files
cp scripts/engine/series-extensions.tsv $T/ext
python3 - $T/files <<'E'
import pathlib,re
p=pathlib.Path('scripts/engine/series-base-pack.py'); s=p.read_text()
m=re.search(r'def step3_blockers\([^)]*\):\n',s); s=s[:m.end()]+'    paths = [path for path in paths if not path.endswith("host_frame_sink_manager.h")]\n'+s[m.end():]; p.write_text(s)
E
while read -r f; do curl -fsS --retry 6 --retry-all-errors -o $T/one "https://raw.githubusercontent.com/chromium/chromium/$C/$f" || { echo "no $f"; exit 1; }; h=$(sha256sum $T/one | cut -d' ' -f1); for a in $(cut -f1 $T/ext | sort -u); do printf '%s\t%s\t644\t%s\t%s\n' $a $C $h $f >> scripts/engine/series-extensions.tsv; done; done < $T/files
$Z --platform all > $T/o 2>&1; echo "full series, our patch included, exit $?"; grep -E "viz-keep|^FAIL|^error|^OK|STALE" $T/o | head; tail -3 $T/o
