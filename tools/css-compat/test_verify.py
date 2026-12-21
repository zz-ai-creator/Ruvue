"""Regression checks for false positives in CSS release evidence."""
import copy
import json
import unittest

from verify import HERE, verify_diagnostics


class DiagnosticEvidence(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.baseline = json.loads((HERE / "warning-baseline.json").read_bytes())

    def setUp(self):
        self.actual = copy.deepcopy(self.baseline)

    def test_order_is_irrelevant(self):
        for row in self.actual.values():
            row["events"].reverse()
        verify_diagnostics(self.actual, self.baseline)

    def test_equal_totals_do_not_hide_missing_diagnostics(self):
        events = self.actual["1"]["events"]
        self.assertNotEqual(events[0], events[1])
        events[0] = events[1]
        with self.assertRaisesRegex(ValueError, "lost"):
            verify_diagnostics(self.actual, self.baseline)

    def test_missing_and_extra_occurrences(self):
        events = self.actual["1"]["events"]
        events.append(events[0])
        with self.assertRaisesRegex(ValueError, "added"):
            verify_diagnostics(self.actual, self.baseline)
        events.pop()
        events.pop()
        with self.assertRaisesRegex(ValueError, "lost"):
            verify_diagnostics(self.actual, self.baseline)

    def test_different_stylesheet_is_rejected(self):
        self.actual["1"]["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "stylesheet"):
            verify_diagnostics(self.actual, self.baseline)


if __name__ == "__main__":
    unittest.main()
