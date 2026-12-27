#!/usr/bin/env bash
set -u
out=$(mktemp -d); fail=0; declare -A pids
sudo apt-get install -y -qq libglib2.0-dev >/dev/null 2>&1
launch() { local n=$1; shift; ( "$@" >"$out/$n" 2>&1 ) & pids[$n]=$!; }
for d in engine/ardiacore-linux; do launch "$(basename $d)-tests" python3 -m unittest discover -s $d/tests -t $d/tests -p 'test_*.py'; done
for n in "${!pids[@]}"; do if wait "${pids[$n]}"; then echo "PASS $n: $(grep -E '^(Ran|OK|# pass|ℹ pass)' "$out/$n" | tr '\n' ' ')"; else echo "FAIL $n"; tail -45 "$out/$n"; fail=1; fi; done
exit $fail
