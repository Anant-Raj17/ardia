import pathlib
import shutil
import subprocess
import tempfile
import unittest

from sanitized_scenarios import RUN_SECONDS, build, build_and_run


TESTS = pathlib.Path(__file__).resolve().parent
ROOT = TESTS.parent
REPO = TESTS.parents[6]
FIXTURE = REPO / "crates/ardia-engine-ipc/tests/fixtures/wire-v1.tsv"


@unittest.skipUnless(shutil.which("clang++"), "clang++ is required")
class IpcFrameTests(unittest.TestCase):
    def test_the_codec_speaks_the_bytes_the_rust_shell_does(self):
        with tempfile.TemporaryDirectory(prefix="ardia-ipc-frame-") as scratch:
            executable = build(
                self,
                scratch,
                [ROOT / "ac_ipc_frame.cc", TESTS / "ipc_frame/scenarios.cc"],
                [TESTS / "ipc_frame", ROOT.parents[2]],
                "-O0",
            )
            result = subprocess.run([str(executable), str(FIXTURE)], capture_output=True, text=True, timeout=RUN_SECONDS)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ipc frame scenarios passed", result.stdout)

    def test_the_router_answers_in_order_and_acts_before_it_acknowledges(self):
        build_and_run(
            self,
            [ROOT / "ac_ipc_frame.cc", ROOT / "ac_ipc_router.cc", TESTS / "ipc_router/scenarios.cc"],
            [TESTS / "ipc_frame", ROOT.parents[2]],
            "ipc router scenarios passed",
        )


class OutOfProcessSwitchTests(unittest.TestCase):
    def test_the_switch_is_stripped_wherever_a_real_profile_is_guarded(self):
        for path in ("engine/ardiacore/src/ardia/core/ac_main_delegate.cc", "scripts/windows/engine/src/ardia/win/main.cc"):
            source = (REPO / path).read_text()
            listed = source.split("kSwitchesThatOpenTheProfile[] = {", 1)[1].split("};", 1)[0]
            self.assertIn('"ardia-out-of-process-engine"', listed, path)
        switches = (REPO / "engine/ardiacore/src/ardia/core/ac_launch_switches.h").read_text()
        self.assertRegex(switches, r'kOutOfProcessEngineSwitch\[\] =\s*"ardia-out-of-process-engine";')


if __name__ == "__main__":
    unittest.main()
