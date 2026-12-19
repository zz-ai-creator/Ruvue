"""Exercise Pulse at both breakpoints and capture the unmodified native frames."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SIZE = 'width="1120px" height="704px"'


def verify(cli, width, height, capture):
    source = (HERE / "App.rv").read_text(encoding="utf-8")
    assert source.count(SIZE) == 1
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        # Vary only the initial native viewport. The component and CSS are shared.
        shutil.copytree(HERE / "daisyui", tmp / "daisyui")
        shutil.copyfile(HERE / "pulse.svg", tmp / "pulse.svg")
        entry = tmp / "App.rv"
        entry.write_text(source.replace(SIZE, f'width="{width}px" height="{height}px"'),
                         encoding="utf-8")
        labels = ["Streams", "Saves", "Daily streams", "Listening devices", "This week"]
        steps = [{"inspect": label} for label in labels]
        if capture and width == 1120:
            steps.append({"screenshot": "docs/media/dashboard.png"})
        steps.extend([{"click": "Dark theme"}, {"inspect": "This week"},
                      {"click": "Previous week"}, {"inspect": "Previous week"},
                      {"assertVisible": "40,410"}, {"assertVisible": "14%"}])
        if capture and width in (1120, 760, 390):
            suffix = "dark" if width == 1120 else str(width)
            steps.append({"screenshot": f"docs/media/dashboard-{suffix}.png"})
        scenario = tmp / "steps.json"
        scenario.write_text(json.dumps(steps), encoding="utf-8")
        run = subprocess.run([cli, "test", entry, "--scenario", scenario, "--json"],
                             cwd=ROOT, stdout=subprocess.PIPE, check=True)
        result = json.loads(run.stdout)
        assert result["ok"] and result["engine"] == "native"
        inspected = [s for s in result["steps"] if s["action"] == "inspect"]
        first, last, daily, devices = [s["layoutBounds"] for s in inspected[:4]]
        assert (last["y"] > first["y"]) == (width <= 640), width
        assert (devices["y"] > daily["y"]) == (width <= 960), width
        for box in (first, last, daily, devices):
            assert 0 <= box["x"] < box["x"] + box["width"] <= width, box
            assert 0 <= box["y"] < box["y"] + box["height"] <= height, box
        light, dark, selected = [s["style"]["background"] for s in inspected[4:]]
        assert light != dark and selected == dark, (light, dark, selected)
        print(f"{width} x {height} OK, primary {light} -> {dark}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--capture", action="store_true")
    args = parser.parse_args()
    for w, h in [(1120,704), (961,704), (960,996), (760,996), (641,996),
                 (640,1280), (390,1280)]:
        verify(args.cli.resolve(strict=True), w, h, args.capture)
