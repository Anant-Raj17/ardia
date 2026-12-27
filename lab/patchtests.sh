#!/usr/bin/env bash
set -o pipefail
sudo apt-get install -y -qq libglib2.0-dev >/dev/null 2>&1
python3 -m unittest discover -s engine/patches/build/tests -t engine/patches/build/tests -p 'test_*.py' >/tmp/a 2>&1 & a=$!
python3 -m unittest discover -s engine/ardiacore-linux/tests -t engine/ardiacore-linux/tests -p 'test_cli*.py' >/tmp/b 2>&1 & b=$!
rc=0; wait $a || rc=1; wait $b || rc=1; for f in /tmp/a /tmp/b; do grep -E "^(Ran|OK|FAILED|FAIL:|ERROR:)" $f; done; (cd engine/patches/build/tests && python3 -m unittest -v test_closed_tabs_file_forgets 2>&1 | grep -E "\.\.\. |^Ran|^OK|^FAILED"); exit $rc
