"""Regression cases for warning reclassification independent of the library versions."""
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from warning_capabilities import inventory


class CapabilityTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.sheet = self.folder / "5" / "library.css"
        self.sheet.parent.mkdir()
        selector = ".item" * 30 + ":has([popover]:popover-open)"
        media = "@media print,(forced-colors:active)"
        prefix = "/* Ω */".encode()
        second = prefix + selector.encode() + b"{}"
        css = second + media.encode() + b"{}"
        self.sheet.write_bytes(css)
        self.write("summary", [{"case": "5"}])
        event = ["selector/relational", "selector", len(prefix), selector[:120]]
        self.write("warning-detail", {"5": dict(
            file="sample.css", sha256=sha256(css).hexdigest(),
            events=[event, event, ["parse/@media-print", "rule", len(second), "@media print"]])})
        self.write("warning-groups", {
            "selector/relational": {"5": 2}, "parse/@media-print": {"5": 1}
        })

    def write(self, name, data):
        (self.folder / (name + ".json")).write_text(json.dumps(data), encoding="utf8")

    def test_full_branch_and_duplicate_location(self):
        result = inventory(self.folder)
        self.assertEqual(result["events"], 3)
        first, second = result["groups"]
        self.assertEqual(first["capability"], "selector/popover-state")
        self.assertEqual(first["fragments"][0]["locations"][0]["count"], 2)
        self.assertEqual(second["capability"], "environment/forced-colors")

    def test_changed_source(self):
        self.sheet.write_bytes(b"other")
        with self.assertRaisesRegex(ValueError, "input differs"):
            inventory(self.folder)

    def test_count_mismatch(self):
        self.write("warning-groups", {})
        with self.assertRaisesRegex(ValueError, "expanded events"):
            inventory(self.folder)


if __name__ == "__main__":
    unittest.main()
