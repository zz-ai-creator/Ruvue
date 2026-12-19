"""Instrument a copy of the public Rust workbench and exercise real host teardown."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def change(file, before, after):
    body = file.read_text(encoding="utf-8")
    assert body.count(before) == 1, (file, before)
    file.write_text(body.replace(before, after), encoding="utf-8")


def exercise(cli, output, cycles):
    workspace = shutil.copytree(ROOT / "examples/rust-workbench", output / "workbench",
                                ignore=shutil.ignore_patterns("target", "ruvue-generated"))
    for manifest in workspace.glob("*/Cargo.toml"):
        manifest.write_text(manifest.read_text().replace("../../../crates/", (ROOT / "crates").as_posix() + "/"),
                            encoding="utf-8")
    kit = workspace / "kit"
    desk = workspace / "timeline"
    shutil.copyfile(ROOT / "tools/timeline-lifetime.rs", kit / "src/audit.rs")
    change(kit / "src/lib.rs", "mod project;", "mod project;\npub mod audit;")
    view = kit / "src/Timeline.rv"
    for color in ("0x158274", "0xc9eae2", "0x085448"):
        line = next(s for s in view.read_text().splitlines() if color in s)
        wrapped = line.replace("Path::rect(", "crate::audit::track(Path::rect(").replace(".unwrap()", ".unwrap())")
        change(view, line, wrapped)
    change(view, 'self.peak = -1;\n        if tasks.after', '''self.peak = -1;
        tasks.latest("background", None, |token| crate::audit::background(|| token.is_cancelled()),
            |_, _| crate::audit::applied()).unwrap();
        if tasks.after''')
    app = desk / "src/App.rv"
    change(app, "shown: bool", "shown: bool, cycles: i32")
    change(app, "shown: true", "shown: true, cycles: 0")
    change(app, "self.shown = !self.shown;", """if !self.shown {
            self.cycles += 1;
            kit::audit::verify(self.cycles as usize);
        }
        self.shown = !self.shown;""")
    change(app, '<Timeline v-if="shown"/>',
           '<Timeline v-if="shown"/><text>Verified {{ cycles }}</text>')
    steps = []
    for i in range(1, cycles + 1):
        steps.extend([{"click": "Last"}, {"assertVisible": "Clip 99999 / gain 0"},
                      {"click": "Preview peak"}, {"click": "Toggle timeline"},
                      {"assertHidden": "Scrub"}, {"click": "Toggle timeline"},
                      {"advanceMs": 100}, {"assertVisible": f"Verified {i}"},
                      {"assertVisible": "Clip 0 / gain 0"}, {"assertVisible": "Preview -1"}])
    (desk / "test.json").write_text(json.dumps(steps))
    subprocess.run([cli, "prepare"], cwd=kit, check=True)
    p = subprocess.run([cli, "test", "--engine", "native", "--json"], cwd=desk,
                       capture_output=True, timeout=180)
    (output / "result.json").write_bytes(p.stdout)
    (output / "host.log").write_bytes(p.stderr)
    data = json.loads(p.stdout)
    assert not p.returncode and data["ok"], str(data["diagnostics"])[:1200]
    assert not data["requiresVm"] and len(data["steps"]) == len(steps)
    print(cycles, "projects released,", 260*cycles, "paths expired,", cycles, "jobs cancelled")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cycles", type=int, default=12)
    args = parser.parse_args()
    assert args.cycles > 0
    args.output.mkdir(parents=True)
    exercise(args.cli.resolve(), args.output.resolve(), args.cycles)
