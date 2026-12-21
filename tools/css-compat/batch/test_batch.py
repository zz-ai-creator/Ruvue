"""Checks for the batch protocol and acceptance rules. No browser or Cargo needed."""

import io
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace

from hosts import FRAME_BYTES, PHASES, SIZE, check_pixels, receive
from PIL import Image
from run import FAMILIES, case, control_digests, orders, write


class BatchTests(unittest.TestCase):
    def test_originals_and_variations(self):
        for i, module in enumerate(FAMILIES):
            native, html = case(i)
            self.assertIn(module.css, native)
            self.assertIn(module.css, html)
            self.assertIn(module.markup, html)
            self.assertIn("type State=bool;", native)
            self.assertIn('v-model="state"', native)
        self.assertEqual(len({case(i)[0] for i in range(1000)}), 1000)

    def test_every_order_is_a_permutation(self):
        runs = orders(1000, 42)
        self.assertEqual(runs, orders(1000, 42))
        self.assertEqual(runs["reverse"], runs["forward"][::-1])
        self.assertNotEqual(runs["random"], runs["forward"])
        for run in runs.values():
            self.assertEqual(sorted(run), list(range(1000)))

    def test_cannot_reuse_stale_or_incomplete_control(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "control.json"
            identity = {"inputs": "a", "count": 1, "exe": "b", "cli": "c"}
            valid = {"identity": identity, "status": "passed", "digests": ["digest"]}
            write(path, valid)
            self.assertEqual(control_digests(path, identity), ["digest"])
            for key in ("inputs", "exe", "cli"):
                with self.assertRaises(RuntimeError):
                    control_digests(path, {**identity, key: "different"})
            for change in ({"status": "failed"}, {"digests": []}):
                write(path, {**valid, **change})
                with self.assertRaises(RuntimeError):
                    control_digests(path, identity)

    def test_truncated_or_reordered_frames_fail(self):
        raw = bytes(FRAME_BYTES * len(PHASES))
        header = b"FRAME 7 4 5\n"

        def host(payload):
            return SimpleNamespace(stdout=io.BytesIO(header + payload))

        self.assertEqual(receive(host(raw), 7), (raw, 4, 5))
        with self.assertRaisesRegex(RuntimeError, "Truncated"):
            receive(host(raw[:-1]), 7)
        with self.assertRaisesRegex(RuntimeError, "Bad response"):
            receive(host(raw), 8)

    def test_one_pixel_error_and_full_frame_boundaries(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp) / "failure"
            expected = Image.new("RGB", SIZE)
            for point in ((0, 0), (199, 95), (208, 0), (303, 95)):
                actual = expected.copy()
                actual.putpixel(point, (0, 0, 1))
                with self.assertRaisesRegex(RuntimeError, "Pixel mismatch"):
                    check_pixels(actual, expected, folder)
                with Image.open(folder / "diff.png") as diff:
                    self.assertEqual(diff.getpixel(point), (0, 0, 1))
            actual = expected.copy()
            actual.putpixel((96, 0), (1, 0, 0))
            check_pixels(actual, expected, folder)
            with self.assertRaisesRegex(RuntimeError, "Pixel mismatch"):
                check_pixels(actual, expected, folder, [(0, 0, *SIZE)])


if __name__ == "__main__":
    unittest.main()
