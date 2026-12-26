import pathlib
import re
import shutil
import tempfile
import unittest

from sanitized_scenarios import build_and_run


TESTS = pathlib.Path(__file__).resolve().parent
FILES = TESTS.parent / "ac_tab_history_files.cc"
HEADER = FILES.with_suffix(".h")
HISTORY = TESTS.parent / "ac_tab_restore_history.cc"
STUBS = TESTS / "cleared_tab_histories"


class ClearedTabHistoriesTests(unittest.TestCase):
    @unittest.skipUnless(shutil.which("clang++"), "clang++ is required")
    def test_a_clear_is_finished_whatever_fails_and_whenever_ardia_restarts(self):
        history = HISTORY.read_text()
        begin = history.index("void ClearTabHistory(")
        clear = history[begin:history.index("\n}\n", begin)] + "\n}\n"
        with tempfile.TemporaryDirectory(prefix="ardia-cleared-tab-histories-") as scratch:
            headers = pathlib.Path(scratch) / "headers"
            for name in re.findall(r'^#include "(base/[^"]+)"', FILES.read_text() + HEADER.read_text(), re.MULTILINE):
                header = headers / name
                header.parent.mkdir(parents=True, exist_ok=True)
                header.write_text('#include "fake_base.h"\n')
            real = headers / "chrome/browser/ardia" / HEADER.name
            real.parent.mkdir(parents=True)
            shutil.copyfile(HEADER, real)
            source = pathlib.Path(scratch) / "scenarios.cc"
            source.write_text((STUBS / "scenarios.cc").read_text().replace("CLEAR_TAB_HISTORY\n", clear))
            build_and_run(self, [FILES, source], [headers, STUBS], "cleared tab histories scenarios passed", scratch)


if __name__ == "__main__":
    unittest.main()
