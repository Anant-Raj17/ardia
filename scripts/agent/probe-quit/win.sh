set -uo pipefail
say() { echo "QUIT $(date +%H:%M:%S) $*"; }
cargo test -p ardia-app --lib --no-run > build.log 2>&1; say "== build exit $?"; grep -E "^(error|warning)" -A7 build.log | head -60
cargo test -p ardia-app --lib -- quit_stops:: quit::extras:: ipc_pipe:: a_quit_counts hot_reload:: closing > t.log 2>&1; say "== tests exit $?"; grep -E "^test result|FAILED|panicked at|^  left|^ right|failed:" t.log | head -40
