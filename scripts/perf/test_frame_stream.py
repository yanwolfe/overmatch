"""Where a running client's frame stream stands, as every frame-cost runner reads it.
Run: python3 -m unittest scripts/perf/test_frame_stream.py"""

import subprocess
import tempfile
import unittest
from pathlib import Path

READER = Path(__file__).resolve().with_name("frame-stream.zsh")
META = '{"k":"meta","tick_hz":32.0}\n'


def row(t):
    return f'{{"drawn":0,"frame_ms":16.0,"t":{t}}}\n'


class FrameStreamTests(unittest.TestCase):
    def read(self, text):
        """(start, span) under the strictest shell options a runner sets; `None` is no stream yet."""
        with tempfile.TemporaryDirectory() as directory:
            stream = Path(directory) / "cond.client.jsonl"
            if text is not None:
                stream.write_text(text)
            result = subprocess.run(
                ["zsh", "-f", "-c", 'set -eu -o pipefail; source "$1"; start="$(frame_stream_start "$2")"; '
                 'span="$(frame_stream_span "$2")"; print -r -- "$start|$span"', "zsh", READER, stream],
                capture_output=True, text=True, check=True)
        self.assertEqual(result.stderr, "")
        return result.stdout.rstrip("\n").split("|")

    def test_the_span_counts_from_the_first_row_that_carries_a_time(self):
        """The runners wait for this span and refuse a run that never reaches it: a reader of line 1
        alone finds no time there and refuses every run, one that counts from 0 accepts a run its
        first `t` too early."""
        start, span = self.read(META + row(1.5) + row(2.0) + row(31.75))
        self.assertEqual((float(start), float(span)), (1.5, 30.25))

    def test_a_stream_without_a_time_yet_reads_as_nothing(self):
        """A client still starting has written no file, no row or only the header. The runner polls
        on: under `set -e` a failing reader would end it instead."""
        for name, text in dict(missing=None, empty="", header=META).items():
            with self.subTest(name):
                self.assertEqual(self.read(text), ["", ""])

    def test_a_row_still_being_written_never_reads_as_later(self):
        """The recorder flushes mid-row. A torn time may cost the runner one more poll; it may not
        end the run early."""
        whole = META + row(0.0) + row(12.5)
        for tail in ('{"drawn":0,"fra', '{"drawn":0,"frame_ms":16.0,"t":', '{"drawn":0,"frame_ms":16.0,"t":13'):
            with self.subTest(tail):
                _, span = self.read(whole + tail)
                self.assertLessEqual(float(span or 0), 13.5)


if __name__ == "__main__":
    unittest.main()
