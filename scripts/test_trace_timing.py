"""Capture readers must refuse unknown timing and keep duration windows at any sample rate."""
import argparse
import tempfile
import unittest
from pathlib import Path

from trace_timing import duration_ticks, fixed_step, positive_seconds, tick_seconds
from track import analyze_transmission


class TraceTimingTests(unittest.TestCase):
    def test_duration_windows_round_up_at_the_capture_rate(self):
        for step in (0.01, 0.125):
            meta = {"fixed_dt": step}
            self.assertEqual(duration_ticks(0.125, meta), 13 if step == 0.01 else 1)
            self.assertEqual(duration_ticks(0, meta), 0)

    def test_metadata_refusal_keeps_the_source_path(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "capture.jsonl"
            for text in ("", '{"t":"meta"}', '{"t":"meta","fixed_dt":0}'):
                path.write_text(text)
                with self.subTest(text=text), self.assertRaisesRegex(ValueError, str(path) + ":"):
                    analyze_transmission.load(path)
            with self.assertRaisesRegex(ValueError, "capture: no meta row"):
                fixed_step(None, "capture")
            for value in (None, True, 0, -1, float("nan"), float("inf"), "64"):
                with self.subTest(value=value), self.assertRaises(RuntimeError):
                    tick_seconds({"tick_hz": value})

    def test_cli_seconds_refuse_values_that_cannot_bound_a_capture(self):
        for text in ("0", "-1", "nan", "inf", "no"):
            with self.subTest(text=text), self.assertRaises(argparse.ArgumentTypeError):
                positive_seconds(text)
        self.assertEqual(positive_seconds("0.52"), 0.52)


if __name__ == "__main__":
    unittest.main()
