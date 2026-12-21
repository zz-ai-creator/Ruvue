"""Run a CSS fixture on distinct native execution paths and verify CLI evidence."""
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess
import time


def host_environment(mode):
    env = dict(os.environ, RUVUE_DEV_HOST=mode)
    # Resolve relative settings before subprocess.run changes into a fixture.
    for key in ("RUVUE_CACHE_DIR", "RUVIS_PATH", "RUVUE_DEV_ROOT", "CARGO_TARGET_DIR"):
        if env.get(key) and not Path(env[key]).is_absolute():
            env[key] = str(Path(env[key]).resolve())
    return env


def rust_fixture(root, mode, case):
    """Reuse the dev model, but give each static source a stable Cargo identity."""
    if mode not in ("required", "off") or not re.fullmatch("[a-z0-9-]+", case):
        raise ValueError((mode, case))
    path = root if mode == "required" else root / "static" / case
    path.mkdir(parents=True, exist_ok=True)
    return path


def verify_actions(report, scenario):
    steps = scenario["steps"] if isinstance(scenario, dict) else scenario
    if not isinstance(steps, list) or not steps or any(
            not isinstance(step, dict) or len(step) != 1 for step in steps):
        raise ValueError("Expected a nonempty scenario of single-action steps")
    expected = [next(iter(step)) for step in steps]
    actual = report.get("steps")
    if (report.get("ok", True) is not True or not isinstance(actual, list) or len(actual) != len(expected)
            or any(not isinstance(step, dict) or step.get("ok") is not True
                   or step.get("action") != action for step, action in zip(actual, expected))):
        raise RuntimeError((expected, report))


def verify_steps(report, scenario, engine, execution):
    verify_actions(report, scenario)
    if (report.get("ok") is not True or report.get("engine") != engine
            or report.get("requiresVm") is not (engine != "native")
            or report.get("execution") != execution):
        raise RuntimeError((engine, execution, report))


def expected_host(source, index, behavior=None):
    script = re.search(rb"<script\b([^>]*)>", source, re.I)
    rust = script and re.search(rb"""\blang\s*=\s*['"]rust['"]""", script[1], re.I)
    if rust:
        return "native", ("rust-view", "static-rust")[index]
    # Scriptless templates may synthesize a model for unbound inputs.
    # Lock that decision to the compiler context, independent of the test report.
    if not script and behavior not in ("static", "script"):
        raise ValueError("Expected a compiler profile for a scriptless template")
    return ("quickjs" if script or behavior == "script" else "native"), ("shared", "compiled")[index]


class NativeHosts:
    def __init__(self):
        self.executables = {}

    def run(self, cli, out, mode, *options):
        # A Rust model always uses rust-view in development, even with
        # RUVUE_DEV_HOST=off. Static Rust generation requires release mode.
        source = (out / "App.rv").read_bytes()
        index = ("required", "off").index(mode)
        scenario = json.loads((out / "steps.json").read_bytes())
        env = host_environment(mode)
        behavior = None
        if not re.search(rb"<script\b", source, re.I):
            profile = json.loads(subprocess.check_output([cli, "context", "App.rv", "--json"], cwd=out, env=env))
            if not profile.get("ok"):
                raise RuntimeError(profile.get("diagnostics"))
            behavior = profile["behavior"]
        engine, execution = expected_host(source, index, behavior)
        if "--engine" in options:
            engine = options[options.index("--engine") + 1]
        command = [cli, "test", "App.rv", "--scenario", "steps.json", *options, "--json"]
        if execution == "static-rust":
            command.append("--release")
        start = time.monotonic()
        result = subprocess.run(command, cwd=out, capture_output=True,
                                env=env)
        elapsed = time.monotonic() - start
        report = None if result.returncode else json.loads(result.stdout)
        if log := os.getenv("RUVUE_CSS_HOST_LOG"):
            row = dict(entry=str(out), mode=mode, seconds=elapsed, returncode=result.returncode,
                       source=hashlib.sha256(source).hexdigest())
            if options:
                row["options"] = list(map(str, options))
            for sheet in ("library.css", "modal.css"):
                if sheet.encode() in source and (out / sheet).is_file():
                    row["stylesheet"] = hashlib.sha256((out / sheet).read_bytes()).hexdigest()
            # Output names differ between hosts. Preserve every action and all other parameters.
            steps = scenario.get("steps") if isinstance(scenario, dict) else scenario
            if isinstance(steps, list):
                actions = [{"screenshot": True} if isinstance(s, dict) and s.keys() == {"screenshot"}
                           else s for s in steps]
                row["scenario"] = hashlib.sha256(json.dumps(actions, sort_keys=True).encode()).hexdigest()
                row["frames"] = actions.count({"screenshot": True})
            if report is not None:
                row.update(execution=report.get("execution"), engine=report.get("engine"),
                           steps=len(report.get("steps", [])), cache=report.get("hostCache"))
            with open(log, "a", encoding="utf8") as stream:
                print(json.dumps(row), file=stream)
        if result.returncode:
            return result
        verify_steps(report, scenario, engine, execution)
        executable = Path(report["executable"]).resolve(strict=True)
        if not index:
            self.executables[source] = executable
        elif executable == self.executables.pop(source, None):
            raise RuntimeError(f"Both hosts ran the same executable {executable}")
        print("verified", report["execution"], executable.name)
        return result
