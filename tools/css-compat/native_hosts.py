"""Run a CSS fixture on distinct native execution paths and verify CLI evidence."""
import json
import os
from pathlib import Path
import subprocess


def verify_steps(report, scenario, engine, execution):
    steps = scenario["steps"] if isinstance(scenario, dict) else scenario
    if not isinstance(steps, list) or not steps or any(
            not isinstance(step, dict) or len(step) != 1 for step in steps):
        raise ValueError("Expected a nonempty scenario of single-action steps")
    expected = [next(iter(step)) for step in steps]
    actual = report.get("steps")
    if (report.get("ok") is not True or report.get("engine") != engine
            or report.get("requiresVm") is not (engine != "native")
            or report.get("execution") != execution
            or not isinstance(actual, list) or len(actual) != len(expected)
            or any(not isinstance(step, dict) or step.get("ok") is not True
                   or step.get("action") != action for step, action in zip(actual, expected))):
        raise RuntimeError((engine, execution, expected, report))


class NativeHosts:
    def __init__(self):
        self.executables = {}

    def run(self, cli, out, mode, *options):
        # A Rust model always uses rust-view in development, even with
        # RUVUE_DEV_HOST=off. Static Rust generation requires release mode.
        source = (out / "App.rv").read_bytes()
        rust = b'<script lang="rust">' in source
        expected = ("rust-view", "static-rust") if rust else ("shared", "compiled")
        index = ("required", "off").index(mode)
        scenario = json.loads((out / "steps.json").read_bytes())
        engine = "native" if rust else "quickjs"
        if "--engine" in options:
            engine = options[options.index("--engine") + 1]
        command = [cli, "test", "App.rv", "--scenario", "steps.json", *options, "--json"]
        if rust and index:
            command.append("--release")
        result = subprocess.run(command, cwd=out, capture_output=True,
                                env=dict(os.environ, RUVUE_DEV_HOST=mode))
        if result.returncode:
            return result
        report = json.loads(result.stdout)
        verify_steps(report, scenario, engine, expected[index])
        executable = Path(report["executable"]).resolve(strict=True)
        if not index:
            self.executables[source] = executable
        elif executable == self.executables.pop(source, None):
            raise RuntimeError(f"Both hosts ran the same executable {executable}")
        print("verified", report["execution"], executable.name)
        return result
