"""Fail closed on input drift and on regressions inside or outside reviewed regions."""
import os
import unittest
from unittest.mock import patch

from PIL import Image, ImageDraw

import browser_case
import visual_policy as policy


class VisualTests(unittest.TestCase):
    def setUp(self):
        self.record = dict(files={"App.rv": "app"}, scenario="steps",
                           pixels={"base.png": "original"}, chrome={"base.png": "chrome"})
        self.image = Image.new("RGB", (40, 40), "white")
        ImageDraw.Draw(self.image).rectangle((5, 5, 12, 17), fill="black")

    def check(self, actual, kind, em=12):
        with policy.replay(self.record, self.record.copy()):
            policy.compare(self.image, actual, [(kind, 0, 0, 30, 30, em)])
        self.assertEqual(len(self.record["visual"]), 1)
        self.assertFalse(policy.reviewing())

    def test_local_profile_requires_explicit_browser(self):
        with patch.dict(os.environ, RUVUE_VISUAL_PROFILE=browser_case.PROFILE,
                        RUVUE_BROWSER="", GITHUB_ACTIONS=""):
            with self.assertRaises(RuntimeError):
                browser_case.hosted()

    def test_local_warp_never_applies_to_actions(self):
        with patch.dict(os.environ, RUVUE_VISUAL_PROFILE=browser_case.PROFILE,
                        RUVUE_LOCAL_WARP="10.0.19041.5794", GITHUB_ACTIONS="true"):
            self.assertFalse(browser_case.local_warp())

    def test_content_cache_and_eviction(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as work:
            path = Path(work) / "frame.png"
            pixels = policy.ReferencePixels(3)
            Image.new("RGBA", (1, 1), (1, 2, 3, 4)).save(path)
            pixels(path).putpixel((0, 0), (8, 8, 8))
            self.assertEqual(pixels(path).getpixel((0, 0)), (1, 2, 3))
            Image.new("RGB", (1, 1), "red").save(path)
            self.assertEqual(pixels(path).getpixel((0, 0)), (255, 0, 0))
            self.assertEqual((pixels.stats["hits"], pixels.stats["decoded"], pixels.stats["bytes"]), (1, 2, 3))
            path.write_bytes(b"invalid")
            with self.assertRaises(OSError):
                pixels(path)

    def test_mae_bands_never_relax_strict_checks(self):
        base = Image.new("RGB", (2, 1))
        for value, band in ((0, "exact"), (1, "low"), (3, "medium"), (4, "high")):
            other = base.copy()
            other.putpixel((0, 0), (value,) * 3)
            self.assertEqual(policy.measure(base, other)["maeBand"], band)
            if value:
                with self.assertRaises(AssertionError):
                    policy.compare(base, other, [])

    def test_strict_without_profile(self):
        altered = self.image.copy()
        altered.putpixel((5, 6), (1, 1, 1))
        with self.assertRaises(AssertionError):
            policy.compare(self.image, altered, [("glyph", 0, 0, 30, 30, 12)])
        with patch.dict(os.environ, RUVUE_VISUAL_PROFILE="unknown", GITHUB_ACTIONS="true"):
            with self.assertRaises(RuntimeError):
                browser_case.hosted()

    def test_changed_input_or_native_frame(self):
        for key in self.record:
            with self.subTest(key=key), self.assertRaises(AssertionError):
                with policy.replay(self.record, {**self.record, key: "changed"}):
                    pass

    def test_control_edge_and_flat_fill(self):
        actual = self.image.copy()
        actual.putpixel((5, 6), (8, 8, 8))
        self.check(actual, "check")
        for point in [(8, 8), (37, 37)]:
            actual.putpixel(point, (1, 1, 1))
            with self.assertRaises(AssertionError):
                self.check(actual, "check")
            self.assertFalse(policy.reviewing())
            actual.putpixel(point, self.image.getpixel(point))

    def test_shifted_missing_or_recolored_glyph(self):
        actual = self.image.copy()
        actual.putpixel((5, 5), (30, 30, 30))
        self.check(actual, "glyph")
        for fill, offset in [("white", 0), ("black", 6), ("red", 0)]:
            actual = Image.new("RGB", self.image.size, "white")
            ImageDraw.Draw(actual).rectangle((5+offset, 5, 12+offset, 17), fill=fill)
            with self.assertRaises(AssertionError):
                self.check(actual, "glyph")

    def test_border_is_outside_text(self):
        actual = self.image.copy()
        actual.putpixel((5, 3), (254, 255, 255))
        with policy.replay(self.record, self.record.copy()):
            with self.assertRaisesRegex(AssertionError, "outside reviewed regions"):
                policy.compare(self.image, actual, [("glyph", 4, 4, 16, 18, 16, (4, 4, 32, 32))])

    def test_inverted_ink(self):
        self.image = Image.new("RGB", (40, 40), "#808080")
        actual = self.image.copy()
        for im, color in [(self.image, "#202020"), (actual, "#e0e0e0")]:
            ImageDraw.Draw(im).rectangle((5, 5, 12, 17), fill=color)
        with self.assertRaisesRegex(AssertionError, "ink color"):
            self.check(actual, "glyph")

    def test_shadow(self):
        actual = self.image.copy()
        actual.putpixel((14, 9), (253, 253, 253))
        self.check(actual, "blur")
        for color in [(252, 253, 254), (230, 230, 230)]:
            actual.putpixel((14, 9), color)
            with self.assertRaises(AssertionError):
                self.check(actual, "blur")

    def test_invalid_geometry(self):
        with self.assertRaises(AssertionError):
            self.check(self.image.crop((0, 0, 38, 38)), "glyph")


if __name__ == "__main__":
    unittest.main()
