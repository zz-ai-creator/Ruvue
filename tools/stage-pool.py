"""Stage desktop and inspect hosts for tools/bench-pool.py in a fresh folder."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess


def stage(args, key, entry, actions):
    scenario = args.folder.parent / (key + "-steps.json")
    steps = json.dumps(actions)
    if scenario.exists() and scenario.read_text() != steps:
        raise ValueError(f"Unexpected scenario at {scenario}")
    scenario.write_text(steps)
    for mode in ("static", "dynamic"):
        name = f"{args.label}-{key}-{mode}"
        for command, prefix in (("build", ""), ("test", "run-")):
            path = args.folder / (prefix + name)
            path.mkdir(parents=True, exist_ok=False)
            cmd = [args.cli, command, entry, "--release", "--json"]
            if mode == "dynamic":
                cmd.append("--dynamic-view")
            if command == "test":
                cmd += ["--scenario", scenario]
            result = subprocess.run(cmd, stdout=subprocess.PIPE)
            data = json.loads(result.stdout)
            if result.returncode or not data["ok"]:
                raise RuntimeError((cmd, data.get("diagnostics")))
            source = Path(data["executable"])
            shutil.copy2(source, path / "app.exe")
            for dll in source.parent.glob("*.dll"):
                shutil.copy2(dll, path)
            if mode == "dynamic":
                if command == "build":
                    shutil.copy2(source.with_suffix(".rvui"), path / "app.rvui")
                else:
                    subprocess.run(["cargo", "run", "--locked", "-p", "ruvue-view",
                                    "--example", "inspect_view", "--",
                                    args.folder / name / "app.rvui", path / "app.rvui"], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("label", choices=["base", "candidate"])
    parser.add_argument("cli", type=Path)
    parser.add_argument("explorer", type=Path, help="Isolated M6.1.5 App.rv")
    parser.add_argument("rufluent", type=Path, help="Rufluent source checkout")
    args = parser.parse_args()
    pilot = args.folder.parent / "fluent"
    pilot.mkdir(exist_ok=True, parents=True)
    source = Path(__file__).with_name("pool-button.rv.in")
    css = args.rufluent / "crates/rufluent/components/button.css"
    for original, target in [(source, pilot / "App.rv"), (css, pilot / "button.css")]:
        if target.exists() and target.read_bytes() != original.read_bytes():
            raise ValueError(f"Unexpected fixture at {target}")
        shutil.copy2(original, target)
    stage(args, "fluent", pilot / "App.rv", [{"click": "Apply"}, {"click": "Reset"}])
    stage(args, "daisy", Path("examples/dashboard/App.rv"),
          [{"click": "Dark theme"}, {"click": "Light theme"}])
    stage(args, "m615", args.explorer,
          [{"awaitTasks": True}, {"click": "文件选择器"}, {"click": "深色主题"}, {"click": "浅色主题"}])


if __name__ == "__main__":
    main()
