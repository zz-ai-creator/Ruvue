"""Regression checks for false positives in CSS release evidence."""
import copy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import json
import os
import subprocess
import unittest

from gate_metrics import counts, run_gate
from measure_static import evidence
from native_hosts import host_environment, expected_host, rust_fixture, verify_steps
from verify import HERE, verify_diagnostics


class StaticGates(unittest.TestCase):
    def test_measurement_requires_assertions(self):
        result = subprocess.run([sys.executable, HERE / "measure_static.py", "--help"],
                                env=dict(os.environ, PYTHONOPTIMIZE="1"), capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"Enable Python assertions", result.stderr)

    def test_relative_cache_is_independent_of_fixture(self):
        from unittest.mock import patch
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
