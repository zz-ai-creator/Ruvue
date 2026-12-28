"""Regression checks for the event matrix verifier. No host build is needed."""
import json
from pathlib import Path
import tempfile
import unittest

from activation_parity import verify
from matrix import hosts, verify_steps


class TraceChecks(unittest.TestCase):
    def test_complete_trace(self):
        actions = ["click", "tree"]
        click, tree = [{"action": action, "ok": True} for action in actions]
        verify_steps({"ok": True, "steps": [click, tree]}, actions, "case")
        failed = dict(click, ok=False)
        for steps in ([click, failed, tree], [click], [click, tree, tree],
                      [tree, click], [failed, tree], [dict(click, ok=1), tree]):
            with self.subTest(steps=steps), self.assertRaises(RuntimeError):
                verify_steps({"ok": True, "steps": steps}, actions, "case")
        with self.assertRaises(RuntimeError):
            verify_steps({"ok": False, "steps": [click, tree]}, actions, "case")

    def test_checkbox_must_match_in_both_modes(self):
        with tempfile.TemporaryDirectory() as root:
            folder = Path(root)
            for entry, engine, mode, _ in hosts("DirectClick"):
                path = folder / f"DirectClick-{entry}-{engine}-{mode}.json"
                nodes = [
                    dict(role="Button", text=None, focused=True, label="Run"),
                    dict(role="Checkbox", text=None, focused=False, checked=True),
                    dict(role=None, text="Log SCNCIDY.", focused=False),
                ]
                steps = [dict(action=a, ok=True) for a in
                         ("click", "tree", "assertVisible", "assertSemantics", "assertFocused")]
                steps[1]["elements"] = nodes
                report = dict(ok=True, engine=engine, execution=mode, requiresVm=False, steps=steps)
                path.write_text(json.dumps(report))
            expected = [("SCNCIDY", True)]
            self.assertEqual(verify(folder, "DirectClick", expected, True), 2)
            for bad in (False, 1, None):
                nodes[1]["checked"] = bad
                path.write_text(json.dumps(report))
                with self.subTest(bad=bad), self.assertRaises(AssertionError):
                    verify(folder, "DirectClick", expected, True)


if __name__ == "__main__":
    unittest.main()
