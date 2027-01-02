"""Check native event matrix coverage without invoking Cargo."""
import ast
import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from delivery import artifact, verify_delivery
from matrix import HERE, ROOT, NATIVE_SCENARIOS, hosts, verify_listener_trace, verify_parity, verify_steps


class DispatchMatrix(unittest.TestCase):
    def test_hosts(self):
        native = {"ReactiveStyle", "CommonClick", "DocumentWheel", "SyncDispatch", "SyncImplicit", "SyncGuard", "SyncHelper", "SyncRemount", "NestedDispatch", "Keyboard",
                  "RebindOnce", "RebindDialog"}
        nested = {"CurrentClick", "ActiveClick", "TargetClick", "TagKeyClick"}
        edit = {"CompositionKeys", "CompositionCancel", "Form"}
        native.update(nested | edit)
        final_actions = {
            "CurrentClick": "assertFocused", "TagKeyClick": "assertFocused",
            "ActiveClick": "assertSemantics", "TargetClick": "assertSemantics",
            "CompositionCancel": "assertValue", "Form": "assertValue",
        }
        # Compare against the actual desktop gate, without importing it or running Cargo.
        gate = ast.parse((ROOT / "tools/web-seal.py").read_text(encoding="utf-8"))
        def desktop_args(path):
            calls = [node for node in ast.walk(gate) if isinstance(node, ast.Call)
                     and isinstance(node.func, ast.Name) and node.func.id == "run"
                     and any(isinstance(arg, ast.Constant) and arg.value == path for arg in node.args)]
            self.assertEqual(len(calls), 1)
            return [arg.value for arg in calls[0].args if isinstance(arg, ast.Constant)]

        self.assertIn("--extended", desktop_args("tools/events/delivery.py"))
        matrix_path = "tools/events/matrix.py"
        command, parity, *flags = desktop_args(matrix_path)
        self.assertEqual((command, parity), (matrix_path, "--require-parity"))
        self.assertEqual(flags[::2], ["--case"] * len(native))
        self.assertCountEqual(flags[1::2], native)
        combinations = 0
        for case in sorted(native):
            with self.subTest(case=case):
                folder = ROOT / "tools/m35" if case == "Keyboard" else HERE
                expected = []
                if case in native:
                    expected.extend([(case, "native", "rust-view", []),
                                     (case, "native", "static-rust", ["--release"])])
                self.assertCountEqual(list(hosts(case)), expected)
                combinations += len(expected)
                scenario = json.loads((folder / NATIVE_SCENARIOS.get(case, case.lower() + ".json")).read_bytes())
                if isinstance(scenario, dict):
                    self.assertEqual(scenario["version"], 1)
                    scenario = scenario["steps"]
                self.assertTrue(scenario)
                self.assertIn(final_actions.get(case, "assertVisible"), scenario[-1])
                self.assertTrue(any("assertVisible" in step for step in scenario))
                if case == "CommonClick":
                    contacts = [s["contact"] for s in scenario if "contact" in s]
                    self.assertEqual([(c["device"], c["phase"]) for c in contacts],
                                     [("touch", phase) for phase in ("start", "end", "start", "cancel", "start", "end")]
                                     + [("pen", "start"), ("pen", "end")])
                    for index, step in enumerate(scenario):
                        if step.get("contact", {}).get("id") in (10, 13) and step["contact"]["phase"] == "start":
                            prior = [s for s in scenario[:index] if "pointerUp" in s or "pointerDown" in s]
                            self.assertEqual(prior[-2:], [{"pointerDown": [350, 160]}, {"pointerUp": [350, 160]}])
                elif case in nested | edit:
                    self.assertTrue(any("key" in step or "click" in step for step in scenario))
                    if case.startswith("Composition"):
                        self.assertTrue(any("ime" in step for step in scenario))
                else:
                    self.assertTrue(any("click" in step or "keyEdge" in step for step in scenario))
                for name, *_ in expected:
                    self.assertTrue((folder / (name + ".rv")).is_file(), name)

        self.assertEqual(combinations, 38)

    def test_listener_trace(self):
        actions = [{"tree": True}, {"click": "Insert"}, {"tree": True}]
        first = [{"elementId": "target", "id": 9}, {"label": "Log"}]
        last = first + [{"label": "Before"}]

        def check(nodes):
            verify_listener_trace({"steps": [{"elements": first}, {}, {"elements": nodes}]},
                                  actions, "listener")

        check(last)
        for invalid in (first, last[1:], last + first[:1], last + first[1:],
                        [dict(first[0], id=10), *last[1:]],
                        [last[0], {"label": "LogF"}, last[2]]):
            with self.subTest(nodes=invalid), self.assertRaises(RuntimeError):
                check(invalid)

    def test_verify_only_never_replaces_evidence(self):
        with TemporaryDirectory() as tmp:
            p = Path(tmp, "sample")
            with self.assertRaises(FileNotFoundError):
                artifact(p, b"missing", True)
            for expected, changed in ((b"abc", b"abd"), ("a\nb", "a\nc")):
                artifact(p, expected, False)
                original = p.read_bytes()
                artifact(p, expected, True)
                with self.assertRaises(RuntimeError):
                    artifact(p, changed, True)
                self.assertEqual(p.read_bytes(), original)

    def test_delivery_requires_listener_output(self):
        names = ["click", "abort", "fullscreenchange"]

        def check(log, boundary):
            elements = [{"elementId": "audit", "label": "Seen " + log}]
            return verify_delivery({"steps": [{"elements": elements}]}, "trace", names, boundary)

        self.assertEqual(check("click", False), ["click"])
        for missing in ("", "keyup", "click click"):
            with self.assertRaises(RuntimeError):
                check(missing, False)
        check("fullscreenchange abort fullscreenchange", True)
        for invalid in ("fullscreenchange fullscreenchange", "abort fullscreenchange",
                        "abort fullscreenchange fullscreenchange fullscreenchange",
                        "error fullscreenchange fullscreenchange"):
            with self.assertRaises(RuntimeError):
                check(invalid, True)

    def test_host_parity(self):
        result = dict(engine="native", steps=[{"action": "tree", "elements": [{"id": 1}]}],
                      events=[{"name": "notify", "args": [True]}], diagnostics=[])
        first = verify_parity(None, result, "development")
        self.assertIs(first, verify_parity(first, dict(result, engine="native"), "release"))
        for field, changed in [("steps", [{"action": "tree", "elements": [{"id": 2}]}]),
                               ("events", [{"name": "notify", "args": [False]}]),
                               ("events", [{"name": "notify", "args": [1]}]),
                               ("diagnostics", [{"code": "unexpected"}])]:
            with self.subTest(field=field), self.assertRaisesRegex(RuntimeError, field):
                verify_parity(first, {**result, field: changed}, "release")

    def test_trace(self):
        actions = ["keydown", "keyup"]
        steps = [dict(ok=True, action=a) for a in actions]
        verify_steps(dict(ok=True, steps=steps), actions, "good")
        for trace in (steps[:1], steps[::-1], steps * 2, [steps[0], dict(steps[1], ok=False)]):
            with self.assertRaises(RuntimeError):
                verify_steps(dict(ok=True, steps=trace), actions, "bad")
        with self.assertRaises(RuntimeError):
            verify_steps(dict(ok=False, steps=steps), actions, "bad")


if __name__ == "__main__":
    unittest.main()
