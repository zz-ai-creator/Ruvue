"""Exercise the reviewed event archive gate without any consumer checkout."""
import json
import tempfile
import unittest
from pathlib import Path

from regression_delta import compare, signature


PIN = "sha256:" + "0" * 64


class RetainedEvents(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.issue = ["a", "events", [["input", None]], [["input", ""]]]
        self.proof = self.root / "proof.json"
        self.host = {"ruvis": PIN}
        self.write_proof()
        self.archive = dict(version=1, renderer="archived", ledger="ledger", cases=[
            dict(group="sample", case="a", input="first", issues=[signature(self.issue)])
        ])

    def write_proof(self):
        self.proof.write_text(json.dumps(dict(
            pin=PIN, ledger="ledger", groups={"h": {"packages": self.host}}
        )))

    def test_path_without_source_identity(self):
        self.host["ruvis"] = None
        self.write_proof()
        with self.assertRaises(ValueError):
            self.run_report([])

    def test_mixed_or_unknown(self):
        self.host["ruvis-core"] = "different"
        self.write_proof()
        with self.assertRaises(ValueError):
            self.run_report([self.issue])
        self.host.clear()
        self.write_proof()
        with self.assertRaises(ValueError):
            self.run_report([])

    def test_archived_renderer_is_not_current(self):
        self.run_report([])
        with self.assertRaises(ValueError):
            compare(self.archive, self.root, pin="archived")

    def test_unlisted_report(self):
        (self.root / "other-report.json").write_text("{}")
        with self.assertRaises(ValueError):
            self.run_report([])

    def run_report(self, issues, source="first"):
        row = dict(group="sample", case="a", input=source, strict=len(issues))
        (self.root / "counts.json").write_text(json.dumps({"1": row}))
        report = dict(issues=issues, cases={"a": []})
        (self.root / "sample-report.json").write_text(json.dumps(report))
        return compare(self.archive, self.root, pin=PIN)

    def test_known_or_resolved(self):
        self.assertEqual(self.run_report([self.issue])["retained"], 1)
        self.assertEqual(self.run_report([])["new"], [])

    def test_duplicate_or_changed(self):
        self.assertEqual(len(self.run_report([self.issue] * 2)["new"]), 1)
        self.assertEqual(len(self.run_report([self.issue], "second")["new"]), 1)
        for i in (1, 2, 3):
            issue = self.issue.copy()
            issue[i] = "changed"
            self.assertEqual(self.run_report([issue])["new"][0]["issue"], issue)

    def test_missing(self):
        self.run_report([])
        (self.root / "sample-report.json").write_text('{"issues":[],"cases":{}}')
        with self.assertRaises(ValueError):
            compare(self.archive, self.root, pin=PIN)


if __name__ == "__main__":
    unittest.main()
