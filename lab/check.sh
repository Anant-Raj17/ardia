#!/usr/bin/env bash
set -u
out=$(mktemp -d); fail=0; mkdir -p proof; declare -A pids
sudo apt-get install -y -qq libglib2.0-dev >/dev/null 2>&1
for p in linux mac; do echo "== extend $p"; timeout 240 python3 scripts/engine/series-base-pack.py extend --platform $p --check-only 2>&1 | tail -12; echo "check-only exit ${PIPESTATUS[0]}"; timeout 400 python3 scripts/engine/series-base-pack.py extend --platform $p --dest "$out/ext-$p" 2>&1 | tail -12; find "$out/ext-$p" -name '*extensions.tsv' -exec cp {} proof/$p.extensions.tsv \; ; done
ls -l proof; cp scripts/engine/series-extensions.tsv "$out/x"; for p in linux mac; do [ -f proof/$p.extensions.tsv ] && grep -vxFf "$out/x" proof/$p.extensions.tsv | grep -v '^#' >> scripts/engine/series-extensions.tsv; done; git diff --stat -- scripts/engine/series-extensions.tsv; cp scripts/engine/series-extensions.tsv proof/series-extensions.tsv
echo "== zero fuzz"; python3 scripts/engine/series-zero-fuzz.py --platform all >"$out/zf" 2>&1; echo "zero-fuzz exit $?"; tail -3 "$out/zf"; grep -A6 -E "^(FAIL|fail|offs).*(viz-keep|error)" "$out/zf"; grep -E "^error" "$out/zf" | head
launch() { local n=$1; shift; ( "$@" >"$out/$n" 2>&1 ) & pids[$n]=$!; }
for d in engine/ardiacore-linux engine/ardiacore-desktop engine/patches/build engine/chromium/src/chrome/browser/ardia; do launch "$(basename $d)-tests" python3 -m unittest discover -s $d/tests -t $d/tests -p 'test_*.py'; done
launch lifecycle python3 scripts/engine/patch-lifecycle-check.py; launch inputs-test python3 scripts/windows/engine/check_inputs_test.py; launch parity python3 scripts/windows/engine/desktop_parity_test.py; launch series-win python3 scripts/windows/engine/series_win_test.py
launch op-coverage node --test scripts/engine/op-coverage.test.mjs; launch conventions node apps/browser/src/conventions.test.mjs; launch wiring node --test packages/ardiacore/tests/fullscreen-own-capture-wiring.test.mjs; launch engine-key node --test engine/engine-key.test.mjs
for n in "${!pids[@]}"; do if wait "${pids[$n]}"; then echo "PASS $n: $(grep -E '^(Ran|OK|# pass|ℹ pass)' "$out/$n" | tr '\n' ' ')"; else echo "FAIL $n"; tail -45 "$out/$n"; fail=1; fi; done
exit $fail
