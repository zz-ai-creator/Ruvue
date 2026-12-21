"""Regression checks for false positives in CSS release evidence."""
import copy
import json
import unittest

from native_hosts import expected_host, verify_steps
from verify import HERE, verify_diagnostics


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
