"""Compare a public Rust workbench under native, TypeScript and JavaScript parents."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = """<script setup lang="ts">
import { Counter, Field, Review, Board } from "kit";
const title = ref("");
const rejected = ref(0);
const shown = ref(true);
function toggle() { shown.value = !shown.value; }
function reject(value: string) { rejected.value++; }
</script>"""


def profile(cli, desk, engine, executable, folder, timeline):
    # The parent owns shown and title. Rows, timers and review state live in Rust.
    actions = [{"click": "Add A"}, {"click": "Toggle B"}, {"click": "Name"},
               {"type": "A"}, {"click": "Review"}, {"key": "Escape"},
               {"click": "Finish Task 1"}, {"click": "Queue Task 1"},
               {"click": "Reverse"}, {"advanceMs": 100}, {"click": "Reverse"},
               {"assertVisible": "Task 1 checks 1"}, {"click": "Remove Task 1"},
               {"click": "Restore"}, {"click": "New task"}]
    if timeline:
        actions = [{"click": label} for label in ("Last", "First") * 50]
        actions += [{"click": "Gain up"}, {"click": "Undo"}, {"click": "Redo"},
                    {"assertVisible": "Clip 0 / gain 1"}]
        actions += [{"pointerDown": [70, 130]}]
        actions += [{"pointerMove": [x, 130]} for x in range(75, 575, 5)]
        actions += [{"pointerUp": [570, 130]}, {"assertVisible": "Clip 99999 / gain 0"}]
    wire = json.loads(subprocess.check_output(
        [cli, "emit", "--engine", engine, "--json"], cwd=desk))["view"]
    wire["mode"] = "inspect"
    process = subprocess.run([executable, '{"command":"measure","theme":"light","scale":1}'],
                             cwd=desk, env=dict(os.environ, RUVUE_VIEW_WATCH="1", RUVUE_TRACE="1",
                                                RUVUE_GRAPHICS_TRACE="1"),
                             input=json.dumps(wire) + "\n" + json.dumps(actions) + "\n",
                             capture_output=True, text=True, timeout=90)
    (folder / "profile.jsonl").write_text(process.stdout, encoding="utf-8")
    (folder / "submissions.log").write_text(process.stderr, encoding="utf-8")
    assert not process.returncode, process.stderr[-900:]
    _, rows, done = map(json.loads, process.stdout.splitlines())
    assert done["done"]
    if timeline:
        assert "canvas Paths(2)" in process.stderr and "drawing paths=" in process.stderr
        assert "canvas Bitmap" not in process.stderr
        for line in process.stderr.splitlines():
            if line.startswith("drawing paths="):
                assert line.endswith(" bitmap=0") and not line.startswith("drawing paths=0 "), line
        validate_timeline(rows)
        return
    validate_profile(actions, rows, engine)


def validate_timeline(rows):
    assert len(rows) == 207
    for index, row in enumerate(rows):
        worker = row["trace"]["worker"]
        stats = worker["native"]
        for field in ("vmCalls", "vmPackets", "vmArgumentBytes", "vmResponseBytes",
                      "listSnapshots", "listDeltas", "rows", "encodedBytes"):
            assert stats[field] == 0, (index, stats)
        if index < 100 or 105 <= index < 205:
            # Selection, retained geometry revision and canvas revision.
            assert worker["patchEntries"] == 3 and 0 < worker["patchBytes"] <= 256, worker


def validate_profile(actions, rows, engine):
    for index, (action, row) in enumerate(zip(actions, rows, strict=True)):
        stats = row["trace"]["worker"]["native"]
        expected = int(engine != "native" and index in (1, 3))
        assert stats["vmCalls"] == stats["vmPackets"] == expected, (action, stats)
        assert stats["listSnapshots"] == 0, (action, stats)
        if index in (6, 9):  # One local row change and one delayed task after reverse.
            assert (stats["rows"], stats["reusedRows"], stats["listDeltas"]) == (1, 99, 1), stats
        if not expected:
            assert stats["vmArgumentBytes"] == stats["vmResponseBytes"] == 0


def check(cli, output, root, timeline):
    desk = root / ("timeline" if timeline else "desk")
    parent = SCRIPT
    if timeline:
        parent = """<script setup lang="ts">
import { Timeline } from "kit";
const shown = ref(true);
function toggle() { shown.value = !shown.value; }
</script>"""
    entry = desk / "src/App.rv"
    template, tail = entry.read_text().split('<script lang="rust">')
    style = tail.split("</script>")[1]
    scenario = desk / "test.json"
    original = json.loads(scenario.read_text())
    report = []
    for lang, vm in [("rust", "native"), ("ts", "quickjs"), ("js", "quickjs"),
                     ("ts", "v8"), ("js", "v8")]:
        if lang != "rust":
            script = parent if lang == "ts" else parent.replace('"ts"', '"js"').replace(": string", "")
            entry.write_text(template + script + style, encoding="utf-8")
        for theme in ("light", "dark"):
            for scale in (1, 2):
                case = f"{lang}-{vm}-{theme}-{scale}"
                folder = output / case
                folder.mkdir()
                ref = output / f"rust-native-{theme}-{scale}"
                steps = []
                frames = []
                for i, step in enumerate(original):
                    steps.append(step)
                    capture = (0, 7, 15, 25, 28, 32, 37, 45, 48) if timeline else (0, 28, len(original)-1)
                    if step.get("assertFocused") == "Done" or i in capture:
                        frames.append(f"{i}.png")
                        steps.append({"screenshot": str(folder / frames[-1])})
                scenario.write_text(json.dumps(steps))
                checks = {}
                for action in ("tree", "test"):
                    p = subprocess.run([cli, action, "--json", "--engine", vm, "--theme", theme,
                                        "--scale", str(scale)], cwd=desk, capture_output=True)
                    (folder / f"{action}.json").write_bytes(p.stdout)
                    if p.returncode:
                        raise RuntimeError((case, action, p.stderr[-800:], p.stdout[-800:]))
                    data = json.loads(p.stdout)
                    assert data["engine"] == vm and data["requiresVm"] == (lang != "rust")
                    baseline = json.loads((ref / f"{action}.json").read_bytes())
                    if action == "tree":
                        checks["tree"] = data["elements"] == baseline["elements"]
                    else:
                        assert len(data["steps"]) == len(steps)
                        checks["events"] = data["events"] == baseline["events"]
                        checks["steps"] = [s for s in data["steps"] if s["action"] != "screenshot"] == [
                            s for s in baseline["steps"] if s["action"] != "screenshot"]
                for frame in frames:
                    checks[frame] = (folder / frame).read_bytes() == (ref / frame).read_bytes()
                if timeline:
                    from PIL import Image
                    with Image.open(folder / "0.png") as start, Image.open(folder / "7.png") as end, Image.open(folder / "32.png") as restored:
                        left, right = (26 * scale, 360 * scale), (661 * scale, 360 * scale)
                        ink = (8, 84, 72)
                        checks["meter"] = (start.getpixel(left)[:3] == end.getpixel(right)[:3] == ink
                                           and start.getpixel(right)[:3] == end.getpixel(left)[:3] != ink)
                        region = tuple(v * scale for v in (24, 296, 664, 340))
                        checks["waveform"] = start.crop(region).tobytes() != end.crop(region).tobytes()
                        checks["remount"] = start.tobytes() == restored.tobytes()
                if theme == "light" and scale == 1:
                    profile(cli, desk, vm, data["executable"], folder, timeline)
                print(case, len(steps), [key for key in checks if not checks[key]], flush=True)
                report.append(dict(case=case, checks=checks, steps=len(steps)))
                (output / "report.json").write_text(json.dumps(report, indent=2))
    assert len(report) == 20 and all(all(row["checks"].values()) for row in report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--timeline", action="store_true")
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        workspace = shutil.copytree(ROOT / "examples/rust-workbench", Path(tmp) / "workbench",
                                    ignore=shutil.ignore_patterns("target", "ruvue-generated"))
        for manifest in workspace.glob("*/Cargo.toml"):
            manifest.write_text(manifest.read_text().replace("../../../crates/", (ROOT / "crates").as_posix() + "/"),
                                encoding="utf-8")
        subprocess.run([args.cli.resolve(), "prepare"], cwd=workspace / "kit", check=True)
        check(args.cli.resolve(), args.output.resolve(), workspace, args.timeline)
