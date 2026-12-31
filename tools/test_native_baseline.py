import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from ci_evidence import native_inventory
from native_baseline import ENTRY, SCENARIO, ROOT, check_build


class NativeGate(unittest.TestCase):
    def test_pin_workload_and_cache(self):
        def report(warm):
            return dict(entry=ENTRY, ok=True, engine="native", requiresVm=False, behavior="rust",
                        execution="static-rust", executable="counter", cached=warm,
                        rebuilt=[] if warm else ["host"],
                        steps=[dict(action=next(iter(s)), ok=True)
                               for s in json.loads((ROOT / SCENARIO).read_bytes())],
                        hostCache=dict(profile="release", renderer="software", key="key", cargoFresh=warm))

        cold, warm = report(False), report(True)
        check_build(cold, warm)
        for invalid in [dict(entry="other.rv"), dict(steps=cold["steps"][:1]),
                        dict(steps=cold["steps"] * 2), dict(steps=cold["steps"][::-1]),
                        dict(requiresVm=True), dict(rebuilt=["host"])]:
            with self.assertRaises(ValueError):
                check_build(cold, dict(warm, **invalid))

    def test_scenario_changes_invalidate_inventory(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "tools").mkdir()
            index = root / "tools/offline-cases.json"
            case = ["App.rv", "steps.json"]
            index.write_text(json.dumps([case]))
            entry = root / case[0]
            entry.write_text('<script lang="rust"></script>')
            steps = root / case[1]
            steps.write_text('[{"assertVisible":"A"}]')
            expected = native_inventory(root)
            steps.write_text('[{"assertVisible":"B"}]')
            self.assertNotEqual(native_inventory(root), expected)
            index.write_text(json.dumps([case, case]))
            with self.assertRaises(ValueError):
                native_inventory(root)
            index.write_text(json.dumps([case]))
            entry.write_text("<template/>")
            with self.assertRaises(ValueError):
                native_inventory(root)
