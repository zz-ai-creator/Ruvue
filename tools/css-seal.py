"""Gate the frozen CSS contract. Full mode also needs Chrome, npm and a desktop renderer."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
SUITE = ROOT / "tools/css-compat"
OUT = ROOT / "target/css-seal"
PYTHON = [sys.executable, "-X", "utf8", "-u"]


def run(*args, cwd=ROOT):
    print("Running", *args, flush=True)
    subprocess.run(args, cwd=cwd, check=True)


def check_inputs():
    with (SUITE / "properties.csv").open(encoding="utf8", newline="") as stream:
        names = [row["property"] for row in csv.DictReader(stream)]
    if len(names) != 496 or len(set(names)) != 496:
        raise ValueError("Expected 496 distinct CSS probes")
    cases = json.loads((SUITE / "visual-cases.json").read_bytes())
    if len(cases) != 69 or len(set(cases)) != 69:
        raise ValueError("Expected 69 different browser frames")
    baseline = json.loads((SUITE / "warning-baseline.json").read_bytes())
    samples = json.loads((SUITE / "samples.json").read_bytes())
    expected = {}
    for index, sample in enumerate(samples, 1):
        expected[str(index)] = sample
        if "matched" in sample:
            expected[f"{index}-matched"] = sample
    if len(expected) != 101 or baseline.keys() != expected.keys():
        raise ValueError("Unexpected sample matrix")
    for key, sample in expected.items():
        if any(baseline[key][field] != sample[field] for field in ("file", "sha256")):
            raise ValueError(f"CSS baseline identity changed in {key}")


def fixtures():
    npm = shutil.which("npm")
    if not npm:
        raise SystemExit("npm is required")
    run(npm, "ci", "--no-audit", "--no-fund", cwd=SUITE)
    entry = SUITE / "node_modules/@tailwindcss/cli/dist/index.mjs"
    for source, output, options in [
        ("tw", "output", []), ("tw", "output.min", ["--minify"]),
        ("responsive", "output-responsive", []), ("gallery", "output-gallery", ["--minify"]),
    ]:
        run("node", entry, "-i", source + ".css", "-o", output + ".css", *options, cwd=SUITE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", action="store_true")
    parser.add_argument("--browser", type=Path)
    args = parser.parse_args()
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Enable Python assertions")
    OUT.mkdir(parents=True, exist_ok=True)
    report = OUT / ("core.json" if args.core else "desktop.json")
    report.unlink(missing_ok=True)
    check_inputs()
    run(*PYTHON, SUITE / "test_verify.py")
    if not args.core:
        if not args.browser or not os.getenv("RUVIS_PATH"):
            parser.error("Full acceptance requires --browser and RUVIS_PATH")
        browser = args.browser.resolve(strict=True)
        renderer = Path(os.environ["RUVIS_PATH"]).resolve(strict=True)
        os.environ["RUVIS_PATH"] = str(renderer)
    run("cargo", "test", "--locked", "-p", "ruvue-compiler", "-p", "ruvue-view",
        "-p", "ruvue-backend-ruvis")
    run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "tag_contracts",
        "contracts_are_available_without_a_project_and_during_repairs")
    run("cargo", "build", "--locked", "-p", "ruvue-cli", "--target-dir", ROOT / "target")
    cli = ROOT / "target/debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")
    digest = hashlib.sha256(cli.read_bytes()).hexdigest()
    # Published references describe the Cargo.lock renderer. Desktop probes
    # separately exercise the additional capabilities in the specified tree.
    run(*PYTHON, ROOT / "tools/docs.py", cli, "--check")
    if not args.core:
        # Geometry and movement must agree across scale changes and both VMs.
        run(*PYTHON, ROOT / "tools/m35/clip.py", cli, renderer)
        for scale in ("1", "1.25", "2"):
            run(*PYTHON, ROOT / "tools/events/matrix.py", cli, renderer,
                "--case", "Movement", "--scale", scale)
        fixtures()
        run(*PYTHON, SUITE / "verify.py", cli, "--browser", browser)
        for extra in ([], ["--script"]):
            run(*PYTHON, SUITE / "pointer_events.py", cli, "--browser", browser, *extra)
            run(*PYTHON, SUITE / "pointer_events.py", cli, "--browser", browser, *extra,
                "--invalid-variable")
        run(*PYTHON, SUITE / "popover_events.py", cli, renderer)
        run(*PYTHON, SUITE / "popover_stack.py", cli, renderer, browser)
        for mode in ("auto", "manual", "hint"):
            for extra in ([], ["--rust"]):
                run(*PYTHON, SUITE / "popover.py", cli, "--browser", browser,
                    "--ruvis-path", renderer, "--mode", mode, "--autofocus", "--blur", *extra)
    if hashlib.sha256(cli.read_bytes()).hexdigest() != digest:
        raise SystemExit("CLI changed during acceptance")
    report.write_text(json.dumps(dict(core=args.core, cli_sha256=digest)), encoding="utf8")


if __name__ == "__main__":
    main()
