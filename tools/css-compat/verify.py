"""Run the CSS compatibility gates against one immutable Ruvue CLI build."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import subprocess
import time

import stylo_preflight
from gate_metrics import counts, run_gate, rust_trace

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
GALLERY = ROOT / "examples/css-gallery"
CANDIDATE_ONLY = {
    "candidate-properties", "candidate-imports", "axis-feedback", "axis-feedback-rust",
    "visibility", "visibility-script", "validator-hint", "text-background", "text-bound",
}


def digest(path):
    with path.open("rb") as stream:
        sha = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
        return sha.hexdigest()


def verify_diagnostics(detail, baseline):
    """Check source identity and event multiplicities, independent of emission order."""
    from collections import Counter

    if detail.keys() != baseline.keys():
        raise ValueError("Changed diagnostic case set")
    differences = []
    for case, expected in baseline.items():
        actual = detail[case]
        if any(actual[key] != expected[key] for key in ("file", "sha256")):
            raise ValueError(f"Changed stylesheet for case {case}")
        old = Counter(map(tuple, expected["events"]))
        new = Counter(map(tuple, actual["events"]))
        for change, events in (("lost", old - new), ("added", new - old)):
            for event, count in events.items():
                differences.append(f"{case} {change} {count} x {event!r}")
    if differences:
        raise ValueError("Review diagnostic changes\n" + "\n".join(differences))


def verify_imports(imports):
    rows = json.loads((imports / "summary.json").read_bytes())
    cases = {row["case"] for row in rows}
    expected = {str(i) for i in range(1, 96)}
    samples = json.loads((HERE / "samples.json").read_bytes())
    expected.update(f"{i}-matched" for i, row in enumerate(samples, 1) if "matched" in row)
    if len(rows) != 101 or cases != expected or any(r["check"] or r["emit"] for r in rows):
        raise ValueError("Incomplete or failed six-library imports")
    if {r["case"] for r in rows if r.get("effect")} != {str(i) for i in range(1, 12)}:
        raise ValueError("Missing emitted-style evidence")
    detail = json.loads((imports / "warning-detail.json").read_bytes())
    if set(detail) != cases:
        raise ValueError("Missing warning trace")
    verify_diagnostics(detail, expected_diagnostics())
    return dict(imports=len(rows), effects=11, warnings=sum(len(case["events"]) for case in detail.values()))


def expected_diagnostics():
    baseline = json.loads((HERE / "warning-baseline.json").read_bytes())
    # Both the registry 0.2.6 and the local candidate advertise pointer-events.
    # Replay the reviewed removals precisely; all other diagnostics must match.
    delta = json.loads((HERE / "pointer-events-delta.json").read_bytes())
    for case, events in delta.items():
        for event in events:
            if event[0] != "style/pointer-events":
                raise ValueError("Unexpected renderer change")
            baseline[case]["events"].remove(event)
    # Ruvis 0.2.6 ships text-background in both profiles.
    for case, offset in (("3", 242031), ("6", 901810), ("9", 267150), ("31", 242002)):
        baseline[case]["events"].remove([
            "style/text-box", "backend", offset,
            "Text backgrounds require a rectangular, clipped text box",
        ])
    # Both profiles now implement paragraph wrapping and spacing. Remove
    # one exact occurrence per reviewed source location, never a whole class.
    for case, offset, name, value in (
        ("2", 27418, "overflow-wrap", "break-word"),
        ("4", 87292, "word-wrap", "break-word"),
        ("8", 29860, "overflow-wrap", "break-word"),
        ("10", 103763, "word-wrap", "break-word"),
        ("21-matched", 761, "word-spacing", "normal"),
        ("30", 24920, "overflow-wrap", "break-word"),
    ):
        baseline[case]["events"].remove([
            f"style/{name}", "backend", offset,
            f"Unsupported Ruvis CSS declaration on div: {name}: {value}",
        ])
    # Pico's universal rule sets no-repeat on both div and text. The box
    # media path accepts this value. Preserve every other warning, including
    # errors for any other repetition mode or source offset.
    for case, offset in (("2", 26879), ("8", 29249), ("30", 24381)):
        for group, tag in (("style/background", "div"), ("style/text-box", "text")):
            baseline[case]["events"].remove([
                group, "backend", offset,
                f"Unsupported Ruvis CSS declaration on {tag}: background-repeat: no-repeat",
            ])
    # A solid border-box fill is now supported. Keep the original log and
    # account for exactly these two declarations, including their offsets.
    for case, offset in (("4", 87348), ("10", 103827)):
        baseline[case]["events"].remove([
            "style/background", "backend", offset,
            "Unsupported Ruvis CSS declaration on div: background-clip: border-box",
        ])
    # Inline alignment now accepts middle and baseline. Unsupported top
    # still diagnoses at the same four offsets, with the new parser wording.
    for case, offset, tag, value in (
        ("1", 4071, "div", "middle"), ("3", 186963, "div", "top"),
        ("4", 53698, "div", "middle"), ("4", 100458, "text", "baseline"),
        ("6", 333838, "div", "middle"), ("6", 901611, "text", "middle"),
        ("7", 9562, "div", "middle"), ("9", 205524, "div", "top"),
        ("10", 64855, "div", "middle"), ("10", 118510, "text", "baseline"),
        ("14", 196, "div", "middle"), ("15", 196, "div", "middle"),
        ("21-matched", 781, "div", "top"), ("28", 4071, "div", "middle"),
        ("31", 186963, "div", "top"), ("38", 125, "text", "middle"),
        ("40", 375, "div", "middle"),
    ):
        events = baseline[case]["events"]
        event = ["style/vertical-align", "backend", offset,
                 f"Unsupported Ruvis CSS declaration on {tag}: vertical-align: {value}"]
        if value == "top":
            events[events.index(event)][3] = "Unsupported vertical-align: top"
        else:
            events.remove(event)
    return baseline


def coverage(imports):
    visual = json.loads((HERE / "results/visual/summary.json").read_bytes())
    if len(visual) != 69 or len({r["case"] for r in visual}) != 69 or not all(r["pass"] for r in visual):
        raise ValueError("Incomplete or failed browser comparison")
    if sorted(row["case"] for row in visual) != json.loads((HERE / "visual-cases.json").read_bytes()):
        raise ValueError("Missing, duplicated or renamed browser case")
    gallery = json.loads((GALLERY / "results/summary.json").read_bytes())
    libraries = {"Pure", "Pico", "Bulma", "Bootstrap", "Daisy", "Tailwind"}
    required = {(name, state) for name in libraries for state in ("base", "focus")}
    if len(gallery) != 12 or {(r["library"], r["state"]) for r in gallery} != required:
        raise ValueError("Incomplete Gallery comparison")
    if not all(r["within_mae"] and (r["state"] != "focus" or r["settled_pass"]) for r in gallery):
        raise ValueError("Failed Gallery comparison")
    return dict(**verify_imports(imports), visual=len(visual), gallery=len(gallery), settled=6)


def read_unique(path):
    def unique(pairs):
        data = dict(pairs)
        if len(data) != len(pairs):
            raise ValueError("Duplicate CSS case")
        return data
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def manifest():
    return read_unique(HERE / "cases.json")


def inventory(cli, browser, out, candidate=True, stylo=None, stylo_cache=None):
    commands = []

    def run(label, *command, registry=False):
        if stylo and label in {"properties", "candidate-properties", "imports", "candidate-imports"}:
            command += ("--stylo", stylo)
            if stylo_cache:
                command += ("--stylo-cache", stylo_cache)
        commands.append((label, command, registry))

    python = [sys.executable, "-X", "utf8", "-u"]
    run("rust", "cargo", "test", "-p", "ruvue-css", "-p", "ruvue-compiler", "-p", "ruvue-backend-ruvis")
    run("properties", *python, HERE / "properties.py", cli, out / "properties.csv", "--check", "--wide", registry=True)
    run("imports", *python, HERE / "run.py", cli, out / "imports", registry=True)
    if candidate:
        run("candidate-properties", *python, HERE / "properties.py", cli, out / "candidate.csv",
            "--check", "--wide", "--candidate")
        run("candidate-imports", *python, HERE / "run.py", cli, out / "candidate-imports")
        run("axis-feedback", *python, HERE / "axis_feedback.py", cli)
        run("axis-feedback-rust", *python, HERE / "axis_feedback.py", cli, "--rust")
        run("visibility", *python, HERE / "pointer_events.py", cli, "--browser", browser, "--visibility")
        run("visibility-script", *python, HERE / "pointer_events.py", cli, "--browser", browser, "--visibility", "--script")
        run("validator-hint", *python, HERE / "validator.py", cli, "--browser", browser, "--hint")
        run("text-background", *python, HERE / "text_background.py", cli, "--browser", browser)
        run("text-bound", *python, HERE / "text_bound.py", cli)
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
    labels = [name for name, _, _ in commands]
    expected = [k for k in manifest() if candidate or k not in CANDIDATE_ONLY]
    if labels != expected or len(set(labels)) != len(labels):
        raise ValueError("Missing, reordered or duplicated CSS gate")
    return commands


def batch_cli(env):
    build = subprocess.run(["cargo", "build", "--locked", "-p", "ruvue-cli",
                            "--message-format=json-render-diagnostics"],
                           cwd=ROOT, env=env, stdout=subprocess.PIPE, check=True)
    artifacts = [json.loads(line) for line in build.stdout.splitlines()]
    binary, = [a["executable"] for a in artifacts if a.get("executable")
               and a["target"]["name"] == "ruvue" and a["profile"]["debug_assertions"]]
    return Path(binary).resolve(strict=True)


def seal_batch(out, cli, browser, env, trace, selected, artifact=None):
    build_env = env.copy()
    if trace:
        trace_file = out / "batch-cli.rustc"
        trace_file.write_bytes(b"")
        build_env["TRACE_FILE"] = str(trace_file)
    start = time.monotonic()
    if env.get("RUVUE_PART") == "batch":
        debug = ROOT / "target/shared/debug/ruvue.exe"
    elif artifact:
        debug = Path(artifact[0]).resolve(strict=True)
        if digest(debug) != artifact[1]:
            raise ValueError("Debug CLI changed after build")
    else:
        debug = batch_cli(build_env)
    cli_build = dict(seconds=time.monotonic() - start, rustc=counts(trace_file) if trace else None)
    fingerprint = digest(debug)
    folder = ROOT / "target/css-batch"
    receipt = out / "batch-receipt.json"
    receipt.unlink(missing_ok=True)
    from batch.reference import BASE, prefer_baseline
    source = ["--browser", browser]
    if prefer_baseline() and not env.get("RUVUE_PART") and set(selected) == {
            k for k,v in manifest().items() if v != "isolated"}:
        source = ["--baseline", BASE]
    command = [sys.executable, "-X", "utf8", HERE / "batch/run.py", debug,
               *source, "--seal", cli, "--out", folder, "--receipt", receipt]
    for label in (selected if source[0] == "--browser" else []):
        command.extend(["--case", label])
    run_gate(out, "batch", command, False, env, trace)
    # Read only the run created by this command, never a previous pass.
    run = Path(json.loads(receipt.read_bytes())["directory"])
    if run.parent.resolve() != folder.resolve():
        raise ValueError("Unexpected batch directory")
    report = read_unique(run / "report.json")
    if (report["status"] != "passed" or report["mode"] != "seal"
            or report["cli"] != fingerprint or digest(debug) != fingerprint
            or report["releaseCli"] != digest(cli)):
        raise ValueError("Batch CLI or status mismatch")
    validate_coverage(report, selected)
    return dict(directory=str(run), cli=fingerprint, groups=list(selected), steps=report["steps"],
                cli_build=cli_build, report_sha256=digest(run / "report.json"))


def validate_coverage(report, selected):
    if not selected or report["status"] != "passed" or report["mode"] != "seal":
        raise ValueError("Expected a nonempty passing batch")
    expected = {}
    for key, spec in selected.items():
        if spec["runner"] in ("relations", "series", "multi"):
            expected.update({f"{key}/{k}": (v[0], v[1]) for k, v in spec["scenarios"].items()})
        else:
            expected[key] = (spec["steps"], spec["behavior"])
    required_rejections = {"viewport_axes/live", "resolution"}.intersection(expected)
    if sorted(report.get("rejections", [])) != sorted(required_rejections):
        raise ValueError("Missing viewport rejection diagnostics")
    if "text_case" in selected or "placeholder" in selected:
        for suite in (report, report["generated"]):
            for group, proof in (("text_case", "literalComparison"), ("placeholder", "aliasComparison")):
                if group in selected and suite.get(proof) is not True:
                    raise ValueError(f"Missing {group} comparisons")
    for suite, scope in ((report, expected), (report["generated"], expected)):
        observed = {k: (len(v["results"]), v["behavior"]) for k, v in suite["inputs"].items()}
        if observed != scope:
            raise ValueError("Batch coverage mismatch")
    if sum(n for n, _ in expected.values()) != report["steps"]:
        raise ValueError("Batch step total mismatch")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", required=True, type=Path)
    stylo_preflight.options(parser)
    parser.set_defaults(stylo=os.getenv("RUVUE_CSS_PREFLIGHT") or None)
    parser.add_argument("--debug-artifact", nargs=2, metavar=("PATH", "SHA256"))
    args = parser.parse_args()
    cli = args.cli.resolve(strict=True)
    browser = args.browser.resolve(strict=True)
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        raise SystemExit("Python assertions must be enabled")
    out = ROOT / "target/css-gates"
    out.mkdir(parents=True, exist_ok=True)
    summary = out / "summary.json"
    summary.unlink(missing_ok=True)
    fingerprint = digest(cli)
    checked = []

    (out / "timings.jsonl").write_bytes(b"")
    trace = os.getenv("RUVUE_CSS_TRACE_RUST") == "1"
    env = rust_trace(out)[0] if trace else os.environ.copy()
    candidate = None
    candidate_enabled = bool(os.getenv("RUVIS_PATH")) or os.getenv("RUVUE_VERIFY_REGISTRY") == "1"
    gates = inventory(cli, browser, out, candidate_enabled,
                      args.stylo.resolve(strict=True) if args.stylo else None,
                      args.stylo_cache.resolve() if args.stylo_cache else None)
    snapshot = out / "contracts.json"
    snapshot.write_bytes((HERE / "cases.json").read_bytes())
    contracts = read_unique(snapshot)
    selected = {name: contracts[name] for name, _, _ in gates if contracts[name] != "isolated"}
    part = os.getenv("RUVUE_PART")
    if part == "batch":
        batch = seal_batch(out, cli, browser, env, trace, selected, args.debug_artifact)
        summary.write_text(json.dumps(dict(batch=batch, cli_sha256=fingerprint,
                                           contracts_sha256=digest(snapshot))), encoding="utf8")
        return
    if part == "css":
        gates = [gate for gate in gates if gate[0] not in selected]
    batch = None
    for label, command, registry in gates:
        if label in selected:
            if batch is None:
                batch = seal_batch(out, cli, browser, env, trace, selected, args.debug_artifact)
                checked.extend(batch["groups"])
            continue
        run_gate(out, label, command, registry, env, trace)
        checked.append(label)
        if label == "imports":
            verify_imports(out / "imports")
        if label == "candidate-imports":
            candidate = verify_imports(out / "candidate-imports")
    if digest(cli) != fingerprint:
        raise SystemExit("CLI changed during the run")
    if sorted(checked) != sorted(label for label, _, _ in gates):
        raise ValueError("Incomplete CSS suite")
    report = dict(contracts_sha256=digest(snapshot), batch=batch, candidate=candidate, cli_sha256=fingerprint, passed=[label for label, _, _ in gates], **coverage(out / "imports"))
    summary.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(report)


if __name__ == "__main__":
    main()
