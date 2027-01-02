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
import tempfile
import time

from ruvis_snapshot import registry_revision, renderer_revision

ROOT = Path(__file__).resolve().parents[1]
SUITE = ROOT / "tools/css-compat"
OUT = ROOT / "target/css-seal"
PYTHON = [sys.executable, "-X", "utf8", "-u"]


def run(*args, cwd=ROOT, env=None, stdout=None):
    print("Running", *args, flush=True)
    start = time.monotonic()
    try:
        return subprocess.run(args, cwd=cwd, check=True, env=env, stdout=stdout)
    except subprocess.CalledProcessError as error:
        if error.stdout:
            print(error.stdout.decode("utf8", errors="replace")[-3000:])
        raise
    finally:
        with (OUT / "timings.jsonl").open("a", encoding="utf8") as log:
            print(json.dumps(dict(command=list(map(str, args)), seconds=time.monotonic()-start)), file=log)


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


def revision(directory):
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=directory, text=True).strip()


def lifecycle(cli, args):
    env = os.environ.copy()
    env.setdefault("RUVUE_CACHE_DIR", str(OUT / "watch-cache"))
    run(*PYTHON, ROOT / "tools/web-seal.py", "--cli", cli,
        env=env if env.get("RUVUE_PART") == "web" else None)
    # The harness keeps its own sources and reuses the job's Cargo dependency artifacts.
    with tempfile.TemporaryDirectory(dir=OUT) as folder:
        subprocess.run([*PYTHON, ROOT / "tools/check-watch-transaction.py", cli, folder],
                       env=env, cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", action="store_true")
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--debug-artifact", nargs=2, metavar=("PATH", "SHA256"))
    args = parser.parse_args()
    head = revision(ROOT)
    evidence = dict(core=args.core, revision=head)
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Enable Python assertions")
    OUT.mkdir(parents=True, exist_ok=True)
    report = OUT / ("core.json" if args.core else "desktop.json")
    report.unlink(missing_ok=True)
    (OUT / "timings.jsonl").unlink(missing_ok=True)
    part = os.getenv("RUVUE_PART")
    if not part or part == "css-core":
        check_inputs()
        run(*PYTHON, SUITE / "test_verify.py")
    if not args.core:
        registry = os.getenv("RUVUE_VERIFY_REGISTRY") == "1"
        if not args.browser or not (registry or os.getenv("RUVIS_PATH")):
            parser.error("Full acceptance requires --browser and RUVIS_PATH")
        browser = args.browser.resolve(strict=True)
        if registry:
            renderer = "crates.io"
            evidence["renderer"] = registry_revision()
        else:
            renderer = Path(os.environ["RUVIS_PATH"]).resolve(strict=True)
            os.environ["RUVIS_PATH"] = str(renderer)
            evidence["renderer"] = renderer_revision(renderer)
    if not part or part == "css-core":
        run("cargo", "test", "--locked", "-p", "ruvue-css", "-p", "ruvue-compiler", "-p", "ruvue-view", "-p", "ruvue-web",
            "-p", "ruvue-backend-ruvis")
        run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "tag_contracts",
            "contracts_are_available_without_a_project_and_during_repairs")
    if part == "css-core":
        from web_workspace import check
        check(run)
        evidence["webWorkspace"] = True
    profile = "debug" if args.core else "release"
    flags = [] if args.core else ["--release"]
    cli = ROOT / "target" / profile / ("ruvue.exe" if os.name == "nt" else "ruvue")
    if part:
        cli = ROOT / "target/shared/release/ruvue.exe"
        evidence["part"] = part
    elif os.getenv("RUVUE_FP") == "1" and not args.core:
        from ci_fingerprint import STATE, read
        state = read(STATE)
        if ("shell" in state["matches"] and cli.is_file()
                and hashlib.sha256(cli.read_bytes()).hexdigest() == state["cli"]):
            evidence["shellSource"] = state["source"]
    if not part and "shellSource" not in evidence:
        run("cargo", "build", "--locked", "-p", "ruvue-cli", "--target-dir", ROOT / "target", *flags)
    digest = hashlib.sha256(cli.read_bytes()).hexdigest()
    # Published references describe the Cargo.lock renderer. Desktop probes
    # separately exercise the additional capabilities in the specified tree.
    if not part or part == "css-core":
        run(*PYTHON, ROOT / "tools/docs.py", cli, "--check")
    if not args.core and not part and os.getenv("RUVUE_LOCAL_WARP") and os.getenv("GITHUB_ACTIONS") != "true":
        run(*PYTHON, SUITE / "visual.py", cli, "--browser", browser, "--font-preflight")
    if not args.core and part in (None, "web"):
        from application_cases import acceptance
        lifecycle(cli, args)
        evidence["lifecycle"] = ["web-seal", "web-idle", "host-studio", "rust-tasks:keyed", "rust-tasks:ordinary",
                                 "rust-tasks:contents", "rust-tasks:reparent", *acceptance(cli)]
    if not args.core and part == "batch":
        fixtures()
        run(*PYTHON, SUITE / "verify.py", cli, "--browser", browser)
    if not args.core and part in (None, "geometry", "css", "interaction"):
        probes = evidence["probes"] = []

        def probe(script, *options):
            run(*PYTHON, script, cli, *options)
            probes.append([script.name, *[arg for arg in options if isinstance(arg, str)]])

    if not args.core and part in (None, "geometry"):
        probe(SUITE / "rollback.py", "--browser", browser)
        # Geometry and movement must agree across scale changes and both VMs.
        probe(ROOT / "tools/m35/clip.py", renderer)
        for scale in ("1", "1.25", "2"):
            probe(ROOT / "tools/events/matrix.py", renderer,
                "--case", "Movement", "--scale", scale)
    if not args.core and part in (None, "css"):
        fixtures()
        extra = ["--debug-artifact", *args.debug_artifact] if args.debug_artifact and not part else []
        probe(SUITE / "verify.py", "--browser", browser, *extra)
    if not args.core and part in (None, "interaction"):
        if part:
            fixtures()
        for extra in ([], ["--script"]):
            probe(SUITE / "pointer_events.py", "--browser", browser, *extra)
            probe(SUITE / "pointer_events.py", "--browser", browser, *extra,
                "--invalid-variable")
        probe(SUITE / "plain_click.py")
        for script in ("details_events.py", "progress_events.py"):
            probe(SUITE / script, renderer)
        probe(SUITE / "popover_events.py", renderer)
        for mode in ([], ["--negative"], ["--focus"], ["--focus", "--manual-parent"]):
            probe(SUITE / "popover_stack.py", renderer, browser, *mode)
        for mode in ("auto", "manual", "hint"):
            for extra in ([], ["--rust"]):
                probe(SUITE / "popover.py", "--browser", browser,
                    *([] if registry else ["--ruvis-path", renderer]), "--mode", mode, "--autofocus", "--blur", *extra)
    if hashlib.sha256(cli.read_bytes()).hexdigest() != digest:
        raise SystemExit("CLI changed during acceptance")
    if revision(ROOT) != head:
        raise SystemExit("Source changed during acceptance")
    if not args.core:
        if (registry_revision() if registry else renderer_revision(renderer)) != evidence["renderer"]:
            raise SystemExit("Renderer changed during acceptance")
    if not args.core and part in (None, "batch", "css"):
        summary = json.loads((ROOT / "target/css-gates/summary.json").read_bytes())
        if summary["cli_sha256"] != digest or (part != "batch" and not summary["candidate"]):
            raise SystemExit("Missing matching desktop evidence")
        evidence["suite"] = summary
    evidence["cli_sha256"] = digest
    report.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
