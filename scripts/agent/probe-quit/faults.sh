set -uo pipefail
node --test scripts/gpui-invariants.test.mjs > /tmp/i.log 2>&1; echo "QUIT guard without faults exit $?"
python3 scripts/agent/probe-quit/faults.py
