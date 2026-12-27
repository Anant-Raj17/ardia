set -uo pipefail
say() { echo "QUIT $(date +%H:%M:%S) $*"; }
cargo test -p ardia-app --lib --no-run > /tmp/build.log 2>&1; say "== build exit $?"; grep -E "^(error|warning)" -A7 /tmp/build.log | head -60
cargo test -p ardia-app --lib -- quit_stops:: quit::extras:: config_theme::tests::stopping config_theme::tests::a_stop user_scripts::tests::a_quit hot_reload:: closing work_offered ipc::unix::tests::a_ no_thread event_journal > /tmp/t.log 2>&1; say "== tests exit $?"; grep -E "^test result|FAILED|panicked at|^  left|^ right|failed:" /tmp/t.log | head -40
