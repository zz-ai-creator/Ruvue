"""Replay unchanged script samples with both engines and compare observable traces."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
SAMPLES = {
    "bindings": "Bindings", "bitmap": "App", "counter": "Counter", "events": "Events",
    "hello-world": "App", "images": "App", "layouts": "LayoutDemo", "native-bridge": "App",
    "people": "People", "recorder": "Recorder", "recorder-js": "Recorder",
    "registry": "RegistryDemo", "settings": "Settings", "typography": "App",
}


def cases():
    for name, entry in SAMPLES.items():
        folder = ROOT / "examples" / name
        steps = "test.json" if name == "typography" else "smoke.json"
        yield name, folder, [entry + ".rv", "--scenario", steps], folder / steps
    for package in ("kit", "reader"):
        folder = ROOT / "examples/source-packages" / package
        yield package, folder, [], folder / "smoke.json"
    folder = ROOT / "crates/ruvue-backend-ruvis/examples"
    for steps in sorted(folder.glob("*.json")):
        entry = steps.stem.capitalize()
        yield "backend-" + entry, folder, [entry + ".rv", "--scenario", steps.name], steps


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--case", action="append", choices=[row[0] for row in cases()])
    args = parser.parse_args()
    cli = args.cli.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    failed = []
    total = 0
    for name, cwd, command, scenario in cases():
        if args.case and name not in args.case:
            continue
        plan = json.loads(scenario.read_text(encoding="utf-8"))
        count = len(plan["steps"] if isinstance(plan, dict) else plan)
        traces = []
        for engine in ("quickjs", "v8"):
            result = subprocess.run([cli, "test", *command, "--engine", engine, "--json"],
                                    cwd=cwd, capture_output=True, text=True, encoding="utf-8")
            base = args.output / f"{name}-{engine}"
            base.with_suffix(".json").write_text(result.stdout, encoding="utf-8")
            base.with_suffix(".log").write_text(result.stderr, encoding="utf-8")
            data = json.loads(result.stdout or "{}")
            steps = data.get("steps", [])
            if (result.returncode or data.get("engine") != engine or not data.get("ok")
                    or data.get("diagnostics") or len(steps) != count or not count
                    or not all(s.get("ok") for s in steps)):
                failed.append(base.name)
                print("FAILED", base.name, str(data.get("diagnostics") or result.stderr)[-400:], flush=True)
                continue
            traces.append((steps, data.get("events")))
            total += count
        if len(traces) == 2:
            if traces[0] != traces[1]:
                failed.append(name)
                print("Trace mismatch", name, flush=True)
            else:
                print(name, count, "steps per engine", flush=True)
    print(total, "successful scenario steps")
    if failed:
        raise SystemExit("Failed: " + ", ".join(failed))


if __name__ == "__main__":
    main()
