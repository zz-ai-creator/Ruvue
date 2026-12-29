"""Contract tests for the two-CPU-renderer replay."""
import tempfile
import unittest
from pathlib import Path

import fixture
import joint


class JointTests(unittest.TestCase):
    def test_tail_does_not_hide_a_single_miss(self):
        result = joint.describe([dict(index=i, total_us=16670 if i < 119 else 18000)
                                 for i in range(120)])
        self.assertEqual(result["total_us"]["p99"], 16670)
        self.assertEqual(result["over_16670_us"], 1)
        self.assertEqual(result["total_us"]["max"], 18000)

    def test_budget_uses_per_event_difference_and_keeps_tail(self):
        # Subtracting independently ranked times would hide the second miss.
        rows = [dict(index=1, total_us=16000, paint_us=13000),
                dict(index=2, total_us=14000, paint_us=9000),
                dict(index=3, total_us=18000, paint_us=14999)]
        stats = joint.describe(rows)
        self.assertEqual(stats["nonpaint_us"]["median"], 3001)
        self.assertEqual(stats["nonpaint_us"]["p99"], 5000)
        self.assertEqual(stats["over_3000_us"], 2)
        self.assertEqual(stats["over_16670_us"], 1)

    def test_budget_requires_paint_timings_for_all_samples(self):
        rows = [dict(index=1, total_us=17000, paint_us=14000),
                dict(index=2, total_us=18000, paint_us=0)]
        self.assertNotIn("nonpaint_us", joint.describe(rows))
        with self.assertRaisesRegex(ValueError, "paint"):
            joint.describe([dict(index=1, total_us=15000, paint_us=15001)])

    def test_separates_feedback_from_matrix_and_detects_a_torn_frame(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            off = bytes(4 * fixture.HEAD)
            on = bytes([1]) * len(off)
            frames = ("down", "up", "up")
            lines = []
            for i, phase in enumerate(frames):
                cols = ["one", "1", phase, str(max(i, 1))]
                lines.append(" ".join(cols + ["0"] * (len(joint.FIELDS) - len(cols))))
            (d / "frames.txt").write_text("\n".join(lines))
            for filename, state in [
                ("one-1-down", on + b"AAAA"),
                ("one-1-down-1", on + b"AAAA"),
                ("one-1-up-1", off + b"AAAA"),
                ("one-1-up-2", off + b"BBBB"),
                ("one-1-up", off + b"BBBB"),
            ]:
                (d / f"{filename}.pixels").write_bytes(state)
            steps = [dict(action="one", index=1, phase=phase, frames=i)
                     for i, phase in enumerate(("down", "up"), 1)]
            result = joint.frame_proof(steps, {"width": 1}, d, d)
            self.assertEqual(result["one-1-up"][0]["toolbar"], "final")
            self.assertEqual(result["one-1-up"][0]["matrix"], "previous")
            self.assertEqual(result["one-1-up"][1]["matrix"], "final")
            (d / "one-1-up-1.pixels").write_bytes(off + b"AABB")
            with self.assertRaisesRegex(ValueError, "torn"):
                joint.frame_proof(steps, {"width": 1}, d, d)

    def test_rejects_missing_render(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "frames.txt"
            log.write_text("one 1 up 2" + " 0" * (len(joint.FIELDS) - 4))
            with self.assertRaisesRegex(ValueError, "order"):
                joint.timeline(log)


if __name__ == "__main__":
    unittest.main()
