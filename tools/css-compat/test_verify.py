"""Regression checks for false positives in CSS release evidence."""
import copy
import hashlib
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import json
import os
import subprocess
import unittest
from unittest.mock import patch

import relations
from compare_batch import compare
from link_inventory import audit

from gate_metrics import counts, run_gate
from measure_static import evidence
from native_hosts import host_environment, expected_host, rust_fixture, verify_steps
from verify import HERE, expected_diagnostics, manifest, verify_diagnostics, seal_batch


class StaticGates(unittest.TestCase):
    def test_comparison_rejects_empty_missing_duplicate_and_wrong_totals(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            path = folder / "report.json"
            report = dict(status="passed", mode="seal", inputs={}, generated={"inputs": {}},
                          quickjs={"inputs": {}}, steps=999)
            path.write_text(json.dumps(report))
            with self.assertRaises(ValueError):
                compare(folder, folder)
            for labels in ([], ["relations", "relations"], ["unknown"]):
                with self.assertRaises(ValueError):
                    compare(folder, folder, labels)
            item = dict(behavior="rust", results=[{}] * 6)
            report["generated"]["inputs"]["alignment"] = item
            report["inputs"]["alignment"] = item
            path.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, "step total"):
                compare(folder, folder, ["alignment"])
            report["steps"] = 6
            path.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, "coverage"):
                compare(folder, folder, ["alignment", "edges"])
            path.write_text('{"status":"passed","status":"failed"}')
            with self.assertRaises(ValueError):
                compare(folder, folder)

    def test_inventory_rejects_partial_batch_even_with_matching_receipt(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            scope = dict(one=dict(runner="pixels", steps=1, behavior="script"),
                         two=dict(runner="pixels", steps=1, behavior="script"))
            contracts = json.dumps(scope).encode()
            (folder / "contracts.json").write_bytes(contracts)
            inputs = dict(one=dict(behavior="script", results=[{}]))
            report = json.dumps(dict(status="passed", mode="seal", steps=1, inputs=inputs,
                                     generated=dict(inputs=inputs), quickjs=dict(inputs=inputs))).encode()
            (folder / "report.json").write_bytes(report)
            seal = dict(directory=str(folder), groups=list(scope), report_sha256=hashlib.sha256(report).hexdigest())
            (folder / "summary.json").write_text(json.dumps(dict(passed=list(scope), batch=seal,
                contracts_sha256=hashlib.sha256(contracts).hexdigest())))
            (folder / "batch-receipt.json").write_text(json.dumps(dict(directory=str(folder))))
            (folder / "timings.jsonl").write_text(json.dumps(dict(label="batch", returncode=0)))
            (folder / "batch.hosts.jsonl").write_bytes(b"")
            with self.assertRaisesRegex(ValueError, "coverage"):
                audit(folder)

    def test_batch_requires_both_engines_and_generated_steps(self):
        selected = {"paint": dict(runner="paint", steps=2, behavior="script")}
        with TemporaryDirectory() as tmp:
            out = Path(tmp)
            cli = out / "cli"
            cli.write_bytes(b"test")
            sha = hashlib.sha256(b"test").hexdigest()
            scope = dict(paint=dict(behavior="script", results=[{}, {}]))
            report = dict(status="passed", mode="seal", cli=sha, releaseCli=sha, steps=2,
                          inputs=scope, quickjs=dict(inputs=scope), generated=dict(inputs=scope))

            def simulate(*args):
                folder = out / "target/css-batch/run"
                folder.mkdir(exist_ok=True, parents=True)
                (out / "batch-receipt.json").write_text(json.dumps(dict(directory=str(folder))))
                (folder / "report.json").write_text(json.dumps(report))

            with patch("verify.ROOT", out), patch("verify.batch_cli", return_value=cli), \
                    patch("verify.run_gate", side_effect=simulate):
                def run():
                    return seal_batch(out, cli, None, {}, False, selected)
                self.assertEqual(run()["groups"], ["paint"])
                for path in ("quickjs", "generated"):
                    report[path]["inputs"] = {}
                    with self.assertRaisesRegex(ValueError, "coverage"):
                        run()
                    report[path]["inputs"] = scope
                scope["paint"]["results"].pop()
                with self.assertRaisesRegex(ValueError, "coverage"):
                    run()

    def test_measurement_requires_assertions(self):
        result = subprocess.run([sys.executable, HERE / "measure_static.py", "--help"],
                                env=dict(os.environ, PYTHONOPTIMIZE="1"), capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"Enable Python assertions", result.stderr)

    def test_relative_cache_is_independent_of_fixture(self):
        with patch.dict(os.environ, RUVUE_CACHE_DIR="my-cache", RUVIS_PATH="../renderer"):
            env = host_environment("off")
            self.assertEqual(Path(env["RUVUE_CACHE_DIR"]), Path("my-cache").resolve())
            self.assertEqual(Path(env["RUVIS_PATH"]), Path("../renderer").resolve())

    def test_fixture_identity(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertEqual(rust_fixture(root, "required", "first"), rust_fixture(root, "required", "next"))
            first = rust_fixture(root, "off", "first")
            self.assertNotEqual(first, rust_fixture(root, "off", "next"))
            self.assertEqual(first, rust_fixture(root, "off", "first"))
            with self.assertRaises(ValueError):
                rust_fixture(root, "off", "../first")

    def test_rustc_counts(self):
        with TemporaryDirectory() as tmp:
            log = Path(tmp) / "rustc"
            log.write_text("___ false true\nlib false false\nlib true false\nruvue_" +
                           "a" * 32 + " true false\n", encoding="utf8")
            self.assertEqual(counts(log), dict(units=3, linkRequests=2, appLinkRequests=1))
            log.write_text("malformed", encoding="utf8")
            with self.assertRaises(ValueError):
                counts(log)

    def test_failure_is_timed_and_propagated(self):
        with TemporaryDirectory() as tmp:
            out = Path(tmp)
            cmd = [sys.executable, "-c", "import os; raise SystemExit(3 if 'RUVIS_PATH' not in os.environ else 0)"]
            with self.assertRaises(SystemExit):
                run_gate(out, "failure", cmd, True, dict(os.environ, RUVIS_PATH="renderer"), False)
            row = json.loads((out / "timings.jsonl").read_bytes())
            self.assertEqual(row["returncode"], 3)
            self.assertGreater(row["seconds"], 0)
            self.assertIsNone(row["rustc"])

    def test_warm_controls(self):
        rows = []
        for mode, path in [("required", "rust-view"), ("off", "static-rust")]:
            for i in range(5):
                rows.append(dict(mode=mode, returncode=0, execution=path, engine="native",
                                 source=str(min(i, 3)), entry=str(min(i, 3)), scenario="resize" if i == 4 else "initial",
                                 steps=12 if i == 4 else 1, frames=6 if i == 4 else 1, cache={"cargoFresh": True}))
            rows.append(dict(mode=mode, returncode=1, source="3", entry="3", scenario="invalid"))

        def check(hosts, units=0):
            return evidence("viewport_axes", hosts, {"units": units}, True)
        self.assertEqual(len(check(rows)), 12)
        for invalid in [rows[:-1], rows[1:], rows + rows[:1], [rows[1], *rows[1:]],
                        [dict(rows[0], source="other"), *rows[1:]], [*rows[:-1], dict(rows[-1], entry="wrong")], [dict(rows[0], engine="v8"), *rows[1:]],
                        [dict(rows[0], cache={"cargoFresh": False}), *rows[1:]]]:
            with self.assertRaises(ValueError):
                check(invalid)
        with self.assertRaises(ValueError):
            check(rows, 1)


class RelationGates(unittest.TestCase):
    def test_model_and_static_entries(self):
        cases = manifest()["relations"]["scenarios"]
        with TemporaryDirectory() as tmp:
            out = Path(tmp)
            seen = {}
            static = set()
            dev_by_model = {}
            for name, source, steps, _, ref, _ in relations.fixtures():
                count, behavior, chrome = cases[name]
                self.assertEqual((len(steps), ref is not None), (count, chrome))
                dev, release = relations.fixture_roots(out, seen, name, source, False)
                if behavior != "rust":
                    self.assertEqual((dev, release), (out, out))
                    continue
                self.assertNotEqual(dev, release)
                self.assertNotIn(release, static)
                static.add(release)
                self.assertEqual(release, out / "static" / name)
                script = source.split("<script", 1)[1].split("</script>", 1)[0]
                self.assertEqual(dev, dev_by_model.setdefault(script, dev))
                if name == "modal":
                    focus = relations.fixture_roots(out, seen, name, source, True)
                    self.assertEqual(dev, focus[0])
                    self.assertNotIn(focus[1], static)
            self.assertEqual((len(static), len(set(dev_by_model.values()))), (19, 8))

    def test_relation_measurement_rejects_changed_work(self):
        cases = list(relations.fixtures())
        names = manifest()["relations"]["scenarios"]
        self.assertEqual([case[0] for case in cases], list(names))
        self.assertEqual(sum(v[0] for v in names.values()), 386)
        self.assertEqual(sum(v[2] for v in names.values()), 27)
        # A single inline model exercises both execution paths without a browser or Cargo.
        case = next(c for c in cases if c[0] == "filtered")
        name, source, steps, _, _, _ = case
        expected = dict(source=hashlib.sha256(source.replace("\n", os.linesep).encode()).hexdigest(),
                        scenario=hashlib.sha256(json.dumps(steps, sort_keys=True).encode()).hexdigest(),
                        steps=len(steps), engine="native", returncode=0, cache={"cargoFresh": True})
        a = dict(expected, mode="required", execution="rust-view", entry="dev")
        b = dict(expected, mode="off", execution="static-rust", entry="release")
        def check(rows, log="Chrome filtered bounds passed"):
            return evidence("relations", rows, {"units": 0}, True, log)
        one = {"relations": {"scenarios": {name: names[name]}}}
        with patch("measure_static.manifest", return_value=one), patch.object(relations, "fixtures", return_value=[case]):
            self.assertEqual(len(check([a, b])), 2)
            with self.assertRaises(ValueError):
                check([a, b], "")
            for bad in ([a], [b, a], [a, a], [a, dict(b, options=["--theme", "dark"])],
                        [a, dict(b, source="stale")], [a, dict(b, scenario="stale")],
                        [a, dict(b, cache={"cargoFresh": False})]):
                with self.assertRaises(ValueError):
                    check(bad)


class HostEvidence(unittest.TestCase):
    def test_host_profiles(self):
        for body, engine, modes in [
                (b"<template><button>One</button></template>", "native", ("shared", "compiled")),
                (b"<script setup lang='ts'>", "quickjs", ("shared", "compiled")),
                (b'<script lang="rust">', "native", ("rust-view", "static-rust"))]:
            for index, mode in enumerate(modes):
                self.assertEqual(expected_host(body, index, "static"), (engine, mode))
        with self.assertRaises(ValueError):
            expected_host(b"<template/>", 0)
        self.assertEqual(expected_host(b"<template><input/></template>", 1, "script"),
                         ("quickjs", "compiled"))

    def test_step_identity_and_execution(self):
        scenario = [{"click": "Open"}, {"assertFocused": "Child"}]
        steps = [{"action": name, "ok": True} for name in ("click", "assertFocused")]
        report = dict(ok=True, engine="quickjs", execution="shared", requiresVm=True, steps=steps)
        for fixture in (scenario, {"version": 1, "steps": scenario}):
            verify_steps(report, fixture, "quickjs", "shared")
            for change in (dict(steps=[]), dict(steps=steps[:-1]), dict(steps=steps[::-1]),
                           dict(steps=steps + steps), dict(engine="v8"), dict(requiresVm=False),
                           dict(execution="compiled"), dict(steps=[steps[0], dict(steps[1], ok=False)])):
                with self.assertRaises(RuntimeError):
                    verify_steps({**report, **change}, fixture, "quickjs", "shared")


class DiagnosticEvidence(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.baseline = json.loads((HERE / "warning-baseline.json").read_bytes())

    def setUp(self):
        self.actual = copy.deepcopy(self.baseline)

    def test_return_of_a_supported_paragraph_warning_fails(self):
        current = expected_diagnostics()
        actual = copy.deepcopy(current)
        event, = (v for v in self.baseline["2"]["events"] if v[:3] == ["style/overflow-wrap", "backend", 27418])
        actual["2"]["events"].append(event)
        with self.assertRaisesRegex(ValueError, "2 added 1"):
            verify_diagnostics(actual, current)

    def test_border_box_clip_diagnostics_cannot_return(self):
        expected = expected_diagnostics()
        for case, offset in (("4", 87348), ("10", 103827)):
            event, = (v for v in self.baseline[case]["events"] if v[2] == offset
                      and v[3].endswith("background-clip: border-box"))
            actual = copy.deepcopy(expected)
            actual[case]["events"].append(event)
            with self.assertRaisesRegex(ValueError, f"{case} added 1"):
                verify_diagnostics(actual, expected)

    def test_no_repeat_removals_are_exact_and_cannot_return(self):
        expected = expected_diagnostics()
        for case, offset in (("2", 26879), ("8", 29249), ("30", 24381)):
            removed = [event for event in self.baseline[case]["events"]
                       if event[2] == offset and event[3].endswith("background-repeat: no-repeat")]
            self.assertEqual(len(removed), 2)
            for event in removed:
                self.assertNotIn(event, expected[case]["events"])
                actual = copy.deepcopy(expected)
                actual[case]["events"].append(event)
                with self.assertRaisesRegex(ValueError, f"{case} added 1"):
                    verify_diagnostics(actual, expected)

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
