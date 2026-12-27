import unittest
from unittest import mock

import out_of_process_engine as engine


def fake_link(number):
    link = mock.Mock()
    link.name = str(number)
    return link


class HoldersFdRaceTest(unittest.TestCase):
    def test_a_descriptor_that_closes_mid_scan_is_skipped_not_the_whole_process(self):
        holder = mock.Mock()
        holder.channel = "/run/ardia/channel.sock"
        links = [fake_link(0), fake_link(1), fake_link(2), fake_link(7)]
        targets = {"0": "/dev/null", "2": "pipe:[1]", "7": holder.channel}

        def readlink(link):
            if link.name == "1":
                raise FileNotFoundError(link.name)
            return targets[link.name]

        with mock.patch.object(engine.pathlib.Path, "iterdir", return_value=links), \
             mock.patch.object(engine.os, "readlink", side_effect=readlink):
            held = engine.Engine.holders(holder, [4321])

        self.assertEqual(held, {4321: [7]})

    def test_a_process_that_exits_mid_scan_is_skipped(self):
        holder = mock.Mock()
        holder.channel = "/run/ardia/channel.sock"
        with mock.patch.object(engine.pathlib.Path, "iterdir", side_effect=FileNotFoundError), \
             mock.patch.object(engine.os, "readlink"):
            held = engine.Engine.holders(holder, [4321])

        self.assertEqual(held, {})


if __name__ == "__main__":
    unittest.main()
