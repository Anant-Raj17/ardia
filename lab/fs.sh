#!/usr/bin/env bash
set -uo pipefail
out=target/fslab; mkdir -p $out
exe=$(cargo test --locked -p ardia-app --test macos_harnesses --no-run --message-format=json 2>$out/build.log | python3 -c 'import json,sys
for l in sys.stdin:
    try: m=json.loads(l)
    except ValueError: continue
    if m.get("executable") and m["target"]["name"]=="macos_harnesses": print(m["executable"])' | tail -1)
[ -x "$exe" ] || { tail -40 $out/build.log; exit 1; }
cd crates/ardia-app
export CI=1
out=../../$out
one() { FS_CASE=$1 "$exe" webkit_exit_teardown > "$out/$1.$2.log" 2>&1 && echo ok || { echo "FAIL $1.$2"; }; }
for c in asking-for-fullscreen entering-fullscreen after-failed-fullscreen in-fullscreen leaving-fullscreen after-fullscreen-crash; do
  s=$SECONDS
  for i in 1 2 3 4 5 6 7 8; do for k in a b c; do one $c $i$k & done; wait; done > $out/$c.result
  echo "$c: $(grep -c ok $out/$c.result) ok, $(grep -c FAIL $out/$c.result) failed, refused at least once: $(grep -lE 'asks=[2-9]|asks=[1-9][0-9]' $out/$c.*.log | wc -l), $((SECONDS - s)) s"
done
exit 0
