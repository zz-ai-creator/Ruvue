"""Compare isolated test processes with one compilation across multiple cases."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def verify(cli, renderer, output):
    command = [cli, "test", "tools/events/InlineDom.rv", "--engine", "native",
               "--ruvis-path", renderer, "--json"]

    def run(options, expected):
        proc = subprocess.run(command + options, capture_output=True)
        assert proc.returncode == expected, (options, proc.stdout, proc.stderr)
        return json.loads(proc.stdout)

    def matrix(rows, expected):
        path = output / "cases.json"
        path.write_text(json.dumps(rows), encoding="utf-8")
        return run(["--matrix", str(path)], expected)

    steps = json.loads(Path("tools/events/inlinedom.json").read_bytes())
    cases = []
    baseline = {}
    for theme in ("light", "dark"):
        for scale in (1, 2):
            name = f"{theme}-{scale}"
            scenario = output / f"{name}.json"
            image = output / f"{name}.png"
            scenario.write_text(json.dumps(steps + [{"screenshot": image.as_posix()}]), encoding="utf-8")
            cases.append(dict(id=name, scenario=str(scenario), theme=theme, scale=scale))
            report = run(["--scenario", str(scenario), "--theme", theme, "--scale", str(scale)], 0)
            baseline[name] = report, hashlib.sha256(image.read_bytes()).digest()
            image.rename(output / f"{name}-single.png")

    result = matrix(cases, 0)
    assert result["ok"]
    for case, actual in zip(cases, result["cases"], strict=True):
        name = case["id"]
        assert actual["id"] == name and actual["exitCode"] == 0
        report, digest = baseline[name]
        assert hashlib.sha256((output / f"{name}.png").read_bytes()).digest() == digest
        for key in ("ok", "steps", "diagnostics", "engine", "requiresVm", "behavior",
                    "execution", "irBytes", "schemaVersion"):
            assert actual["result"][key] == report[key], (name, key)

    bad = output / "intentional-failure.json"
    bad.write_text('[{"assertVisible":"Intentionally absent"}]', encoding="utf-8")
    result = matrix([cases[0], dict(id="fail", scenario=str(bad)), cases[-1]], 1)
    assert not result["ok"]
    assert [case["exitCode"] for case in result["cases"]] == [0, 1, 0]
    first = cases[0]
    for invalid in ([], [first, first], [dict(first, scale=0)], [dict(first, engine="v8")]):
        failure = matrix(invalid, 1)
        assert not failure["ok"] and failure["diagnostics"]


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions required")
    with tempfile.TemporaryDirectory() as directory:
        verify(*sys.argv[1:], Path(directory))
    print("Four reports and PNGs matched. Failure isolation and invalid inputs passed.")
