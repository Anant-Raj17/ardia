set -uo pipefail
say() { echo "QUIT $(date +%H:%M:%S) $*"; }
cargo fmt -p ardia-app; git diff --no-color > /tmp/fmt.diff; git diff --quiet || { say "== fmt diff"; cat /tmp/fmt.diff | sed 's/^/FMT|/'; }
node --test scripts/gpui-invariants.test.mjs > /tmp/inv.log 2>&1; say "== invariants exit $?"; grep -E "^not ok|^✖|AssertionError|has no function" /tmp/inv.log | sort -u | head -12
node apps/browser/src/conventions.test.mjs > /tmp/conv.log 2>&1; say "== conventions exit $?"; grep -E "^✖" /tmp/conv.log | sort -u | head
timeout 3000 cargo test -p ardia-app --lib --no-run > /tmp/build.log 2>&1; say "== build exit $?"; grep -E "^(error|warning)" -A7 /tmp/build.log | head -90
timeout 900 cargo test -p ardia-app --lib -- plugins::v3::tests:: quit_stops:: quit::extras:: config_theme::tests::stopping config_theme::tests::a_stop user_scripts::tests::a_quit hot_reload:: closing work_offered ipc::unix::tests::a_ no_thread event_journal > /tmp/t.log 2>&1; say "== tests exit $?"; grep -E "^test result|FAILED|panicked at|^  left|^ right|failed:" /tmp/t.log | head -40
git add -A; git -c user.name=x -c user.email=x@x commit -qm wip
timeout 3000 scripts/gpui-checks.sh --touched lint clippy > /tmp/l.log 2>&1; say "== lint clippy exit $?"; grep -vE "^ *(Compiling|Checking|Downloaded|Downloading|Finished)" /tmp/l.log | tail -45
