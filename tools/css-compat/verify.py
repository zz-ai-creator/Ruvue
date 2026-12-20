"""Run the CSS compatibility gates against one immutable Ruvue CLI build."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
GALLERY = ROOT / "examples/css-gallery"


def digest(path):
    with path.open("rb") as stream:
        sha = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
        return sha.hexdigest()


def coverage(imports):
    rows = json.loads((imports / "summary.json").read_bytes())
    cases = {row["case"] for row in rows}
    expected = {str(i) for i in range(1, 96)}
    samples = json.loads((HERE / "samples.json").read_bytes())
    expected.update(f"{i}-matched" for i, row in enumerate(samples, 1) if "matched" in row)
    if len(rows) != 101 or cases != expected or any(r["check"] or r["emit"] for r in rows):
        raise ValueError("Incomplete or failed six-library imports")
    if {r["case"] for r in rows if r.get("effect")} != {str(i) for i in range(1, 12)}:
        raise ValueError("Missing emitted-style evidence")
    visual = json.loads((HERE / "results/visual/summary.json").read_bytes())
    if len(visual) != 69 or len({r["case"] for r in visual}) != 69 or not all(r["pass"] for r in visual):
        raise ValueError("Incomplete or failed browser comparison")
    gallery = json.loads((GALLERY / "results/summary.json").read_bytes())
    libraries = {"Pure", "Pico", "Bulma", "Bootstrap", "Daisy", "Tailwind"}
    required = {(name, state) for name in libraries for state in ("base", "focus")}
    if len(gallery) != 12 or {(r["library"], r["state"]) for r in gallery} != required:
        raise ValueError("Incomplete Gallery comparison")
    if not all(r["within_mae"] and (r["state"] != "focus" or r["settled_pass"]) for r in gallery):
        raise ValueError("Failed Gallery comparison")
    detail = json.loads((imports / "warning-detail.json").read_bytes())
    if set(detail) != cases:
        raise ValueError("Missing warning trace")
    return dict(imports=len(rows), effects=11, visual=len(visual), gallery=len(gallery),
                settled=6, warnings=sum(len(case["events"]) for case in detail.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True, type=Path)
    args = parser.parse_args()
    cli = args.cli.resolve(strict=True)
    browser = args.browser.resolve(strict=True)
    if not __debug__:
        raise SystemExit("Python assertions must be enabled")
    out = ROOT / "target/css-gates"
    out.mkdir(parents=True, exist_ok=True)
    summary = out / "summary.json"
    summary.unlink(missing_ok=True)
    fingerprint = digest(cli)
    checked = []

    def run(label, *command):
        log = out / (label + ".log")
        print("Running", label, flush=True)
        with log.open("wb") as stream:
            result = subprocess.run(command, cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT)
        if result.returncode:
            raise SystemExit(f"{label} failed ({result.returncode}), see {log}")
        checked.append(label)

    python = [sys.executable, "-X", "utf8", "-u"]
    run("rust", "cargo", "test", "-p", "ruvue-compiler", "-p", "ruvue-backend-ruvis")
    run("properties", *python, HERE / "properties.py", cli, out / "properties.csv", "--check")
    run("imports", *python, HERE / "run.py", cli, out / "imports")
    run("warning-capabilities", *python, HERE / "warning_capabilities.py", out / "imports")
    for name in ("relations", "computed", "constraints", "layers", "edges", "composite", "background_stack_bytes", "background_slots", "linear_masks", "hue", "drop_shadow", "drop_shadow_blur", "orientation", "viewport_axes", "resolution", "dimension_inherit", "flex_keywords", "spacing_keywords", "paint_reset", "static_math", "atomic_sizing", "spacing_queries", "alignment", "grid_keywords", "grid_lines", "grid_implicit", "grid_named", "intrinsic", "blur", "wrapping", "placeholder", "floating", "generated", "states", "siblings", "menu", "tabs", "progress", "progress_parts", "input_direction", "dropdown", "validator", "text_corners", "outline", "shadows", "visual"):
        run(name, *python, HERE / (name + ".py"), cli, "--browser", browser)
    for name in ("paint_reset", "static_math", "atomic_sizing", "background_slots", "spacing_queries", "grid_keywords", "grid_lines", "grid_implicit", "grid_named"):
        run(name + "-script", *python, HERE / (name + ".py"), cli, "--browser", browser, "--script")
    run("paired-stops", *python, HERE / "layers.py", cli, "--browser", browser, "--paired")
    run("media-logic", *python, HERE / "orientation.py", cli, "--browser", browser, "--logical")
    run("outline-script", *python, HERE / "outline.py", cli, "--browser", browser, "--script")
    run("progress-parts-script", *python, HERE / "progress_parts.py", cli, "--browser", browser, "--script")
    run("hint-state", *python, HERE / "hint_state.py", cli, "--browser", browser)
    run("hint-state-script", *python, HERE / "hint_state.py", cli, "--browser", browser, "--script")
    for suffix, options in (("", []), ("-ms", ["--ms"])):
        run("select-indicator" + suffix, *python, HERE / "select_indicator.py", cli, "--browser", browser, *options)
        run("select-indicator-script" + suffix, *python, HERE / "select_indicator.py", cli, "--browser", browser, "--script", *options)
    run("scrollbar-parts", *python, HERE / "scrollbar_parts.py", cli, "--browser", browser)
    run("scrollbar-parts-script", *python, HERE / "scrollbar_parts.py", cli, "--browser", browser, "--script")
    run("progress-parts-ms", *python, HERE / "progress_parts.py", cli, "--browser", browser, "--ms")
    run("progress-parts-ms-script", *python, HERE / "progress_parts.py", cli, "--browser", browser, "--ms", "--script")
    run("progress-parts-moz", *python, HERE / "progress_parts.py", cli, "--browser", browser, "--moz")
    run("alignment-script", *python, HERE / "alignment.py", cli, "--browser", browser, "--script")
    run("spacing-keywords-script", *python, HERE / "spacing_keywords.py", cli, "--browser", browser, "--script")
    run("flex-keywords-script", *python, HERE / "flex_keywords.py", cli, "--browser", browser, "--script")
    run("dimension-inherit-script", *python, HERE / "dimension_inherit.py", cli, "--browser", browser, "--script")
    run("linear-masks-script", *python, HERE / "linear_masks.py", cli, "--browser", browser, "--script")
    run("background-stack-script", *python, HERE / "background_stack_bytes.py", cli, "--browser", browser, "--script")
    run("drop-shadow-script", *python, HERE / "drop_shadow.py", cli, "--browser", browser, "--script")
    run("starting-style", *python, HERE / "starting_style.py", cli, "--browser", browser)
    run("starting-scale", *python, HERE / "starting_style.py", cli, "--browser", browser, "--scale")
    run("starting-ancestor", *python, HERE / "starting_style.py", cli, "--browser", browser, "--scale", "--ancestor")
    run("starting-delayed-translate", *python, HERE / "starting_style.py", cli, "--browser", browser, "--translate", "--ancestor")
    run("font-shorthand", *python, HERE / "font_shorthand.py", cli, "--browser", browser)
    run("constraint-focus", *python, HERE / "constraints.py", cli, "--browser", browser, "--focus-chain")
    run("text-background-clipped", *python, HERE / "text_background.py", cli, "--browser", browser, "--clipped")
    run("text-bound-clipped", *python, HERE / "text_bound.py", cli, "--clipped")
    for name, flags in [("popover", []), ("popover-rust", ["--rust"]), ("popover-autofocus", ["--autofocus"])]:
        run(name, *python, HERE / "popover.py", cli, "--browser", browser, *flags)
    run("contents", *python, HERE / "contents.py", cli, "--browser", browser)
    run("contents-order", *python, HERE / "contents_order.py", cli, "--browser", browser)
    run("boxed-order", *python, HERE / "contents_order.py", cli, "--browser", browser, "--boxed")
    run("contents-order-rust", *python, HERE / "contents_order.py", cli, "--browser", browser, "--rust")
    run("contents-grid", *python, HERE / "contents.py", cli, "--browser", browser, "--grid")
    run("details-content", *python, HERE / "details_content.py", cli, "--browser", browser)
    run("details-content-owner", *python, HERE / "details_content.py", cli, "--browser", browser, "--owner-state")
    run("details-content-inherit", *python, HERE / "details_content.py", cli, "--browser", browser, "--inherit")
    run("disclosure", *python, HERE / "disclosure.py", cli, "--browser", browser)
    run("bound-corners", *python, HERE / "text_corners.py", cli, "--browser", browser, "--bound")
    run("siblings-flex", *python, HERE / "siblings.py", cli, "--browser", browser, "--flex", "--strict")
    run("gallery", *python, GALLERY / "gallery.py", "--cli", cli, "--browser", browser)
    for name in ("interaction", "text_case", "open_state", "overlay_state", "overlay_relations", "editable", "intrinsic_text", "font_variant"):
        run(name, *python, HERE / (name + ".py"), cli)
    run("release", *python, ROOT / "tools/motion/release.py", cli)
    if digest(cli) != fingerprint:
        raise SystemExit("CLI changed during the run")
    report = dict(cli_sha256=fingerprint, passed=checked, **coverage(out / "imports"))
    summary.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(report)


if __name__ == "__main__":
    main()
