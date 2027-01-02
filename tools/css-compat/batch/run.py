"""Development-only CSS batches using the standard Preview and the original oracles."""
import argparse
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(HERE), str(HERE.parent)]
import browser_case
import visual_policy
from browser_case import chrome
from prime_fonts import prime_editor_font
from native_hosts import verify_actions, verify_steps
from offline_batch import batch, digest, encode, require
from ruvis_snapshot import LOCAL, source_revision
from verify import ROOT, inventory, manifest
from functools import cache, partial
import computed
import relations
import orientation
import text_case
import disclosure
import states
from filter import prepare as prepare_filter
import placeholder
import viewport_axes
from viewport_case import reject_zero_width
from PIL import Image


def plan(selected):
    entries = manifest()
    groups = {}
    for name, command, _ in inventory(None, None, ROOT):
        spec = entries[name]
        if spec == "isolated":
            continue
        if spec["runner"] in ("relations", "series", "multi"):
            groups[name] = {f"{name}/{key}": dict(steps=n, behavior=b, browser=c, runner=spec["runner"])
                            for key, (n, b, c) in spec["scenarios"].items()}
        else:
            item = dict(spec, browser=True)
            if spec["runner"] in ("scenario", "pixels"):
                item["module"] = next(p.stem for p in command if isinstance(p, Path) and p.parent == HERE)
                item["browser"] = "--browser" in command
                item["options"] = [v for v in command if isinstance(v, str) and v.startswith("--") and v != "--browser"]
            elif spec["runner"] == "paint":
                item["module"] = next(p.stem for p in command if isinstance(p, Path) and p.parent == HERE)
                if item["module"] == "text_background":
                    item["unclipped"] = "--clipped" not in command
                item["structured"] = "--script" in command
            groups[name] = {name: item}
    all_cases = {k: v for group in groups.values() for k, v in group.items()}
    chosen = {}
    for name in selected or groups:
        if name in entries and name not in groups:
            raise ValueError(f"{name} requires the standalone CSS gate")
        if name not in groups and name not in all_cases:
            raise ValueError(f"Unknown CSS case: {name}")
        if name.startswith("placeholder/"):
            raise ValueError("Select placeholder as a whole for alias comparisons")
        if name.startswith("text_case/"):
            raise ValueError("Select text_case as a whole for the literal glyph comparisons")
        for key in groups.get(name, [name]):
            require(key not in chosen, f"Duplicate selection: {key}")
            chosen[key] = all_cases[key]
    require(chosen, "No cases selected")
    return chosen, [name for name, mode in entries.items() if mode == "isolated"]


def prepare_inputs(browser, cases, work, report, layout_browser=None):
    fixtures = {}
    if any(s["runner"] == "relations" for s in cases.values()):
        for name, *data in relations.fixtures():
            require(name not in fixtures, name)
            fixtures[name] = data
        expected = manifest()["relations"]["scenarios"]
        require(list(fixtures) == list(expected), "Changed relations inventory")
    disclosures = {name: (source, actions) for name, source, actions in disclosure.fixtures()}
    if any(key in cases for key in ("disclosure/rust", "disclosure/scriptless")):
        disclosure.check_browser(browser)
    series = {}
    for group in ("orientation", "media-logic", "text_case"):
        if not any(key.startswith(group + "/") for key in cases):
            continue
        folder = work / group
        folder.mkdir()
        if group == "text_case":
            entries = {key: (source, None) for key, source in text_case.fixtures()}
        else:
            entries = {key: (source, path) for key, source, path in
                       orientation.fixtures(browser, folder, group == "media-logic")}
        require(list(entries) == list(manifest()[group]["scenarios"]), group)
        series[group] = entries
    inputs, paints, references = [], {}, {}
    for name, spec in cases.items():
        report["active"] = name
        out = work / name
        out.mkdir(parents=True)
        theme = None
        if spec["runner"] == "relations":
            source, steps, theme, ref, _ = fixtures[name.split("/")[1]]
            (out / "App.rv").write_text(source, encoding="utf8")
            require(spec["browser"] == (ref is not None), name)
            if ref is not None:
                if name == "relations/modal":
                    ref["sheet"] = relations.modal_sheet()
                    (out / "modal.css").write_bytes(ref["sheet"])
                relations.compare_browser(browser, source, steps, **ref)
        elif spec["runner"] == "multi":
            group, slot = name.split("/")
            if group == "placeholder":
                steps, paints[name] = placeholder.prepare(browser, out, slot)
            elif group == "viewport_axes":
                steps, paints[name] = viewport_axes.prepare(browser, out, slot)
            elif group == "states":
                if slot == "side":
                    steps, paints[name] = prepare_filter(browser, out, True)
                else:
                    steps = states.prepare(browser, out, slot)
            elif group == "disclosure":
                source, steps = disclosures[slot]
                (out / "App.rv").write_text(source, encoding="utf8")
            else:
                raise ValueError(group)
        elif spec["runner"] == "series":
            group, slot = name.split("/")
            source, reference = series[group][slot]
            (out / "App.rv").write_text(source, encoding="utf8")
            if reference:
                reference.replace(out / "chrome-frame.png")
            steps = [{"screenshot": str(out / "actual.png")}]
        elif spec["runner"] in ("scenario", "pixels"):
            reference = layout_browser if layout_browser and spec["runner"] == "scenario" else browser
            prepared = importlib.import_module(spec["module"]).prepare(reference, out, spec["options"])
            if spec["runner"] == "pixels":
                steps, paints[name] = prepared
            else:
                steps = prepared
        elif spec["runner"] == "computed":
            steps = computed.prepare(browser, out)
        else:
            module = importlib.import_module(spec["module"])
            fixture = module.unclipped if spec.get("unclipped") else module.fixture
            steps = fixture.prepare(browser, out, spec["structured"], references)
            paints[name] = partial(fixture.verify, out)
        require(len(steps) == spec["steps"], (name, len(steps), spec))
        # Independent CLI fixtures may use names relative to their own working
        # directory. A shared process needs an explicit case-local destination.
        for step in steps:
            if "screenshot" in step:
                path = (out / step["screenshot"]).resolve()
                require(path.parent == out and path.suffix == ".png", (name, path))
                step["screenshot"] = str(path)
        files = [out / "App.rv", *sorted(out.glob("*.css"))]
        scenario = out / "steps.json"
        scenario.write_bytes(encode(steps))
        inputs.append(dict(id=name, files=list(map(str, files)), scenario=str(scenario), theme=theme))
        report["inputs"][name] = dict(behavior=spec["behavior"], files={p.name: digest(p.read_bytes()) for p in files},
            theme=theme, steps=len(steps), scenario=digest(encode(steps).replace(encode(str(out))[1:-1], b"$CASE")),
            chrome={p.name: digest(p.read_bytes()) for p in out.glob("chrome*.png")})
    report["referenceTriplets"] = len(references)
    return inputs, paints


def visual_baseline():
    data = json.loads((HERE / "native-goldens.json").read_bytes())
    if browser_case.local_warp():
        # Three independent Chrome runs of the original fixture at data["source"].
        require(data["source"] == "2bb67fa5ce8c4adf3ad015fc97c3164a4ac56664", "Unknown capture source")
        data["cases"]["drop_shadow_blur"]["chrome"].update({
            "chrome-base.png": "17e04d38aa8182fc2210ef5da1ef24e81822c65384e0a2030b03df1eb0eced5a",
            "chrome-reset.png": "2feec9c8c98571e332517cb2b3f92079fdf60e9967f59d1b5994e8c85f0004df",
        })
    return data


@cache
def goldens():
    if not browser_case.hosted():
        return {}
    data = visual_baseline()
    require(data["profile"] == browser_case.PROFILE, "unknown baseline")
    return data["cases"]


def check_output(name, work, paints, report, mode):
    # Some oracles move screenshots to mode-specific filenames. Record just
    # this replay's raw frames before any such move or crop.
    steps = json.loads((work / name / "steps.json").read_bytes())
    frames = [Path(step["screenshot"]) for step in steps if "screenshot" in step]
    require(len(set(frames)) == len(frames), (name, "repeated frame destination"))
    report["inputs"][name]["pixels"] = {p.name: digest(p.read_bytes()) for p in frames}
    if browser_case.hosted() and report.get("mode") == "seal":
        # Save frames before case-specific checks move or overwrite them.
        for frame in frames:
            (frame.parent / f"raw-{mode}-{frame.name}").write_bytes(frame.read_bytes())
    if name.startswith(("orientation/", "media-logic/")):
        orientation.compare(work / name / "actual.png", work / name / "chrome-frame.png")
    if name.startswith("text_case/") and not report.get("literalComparison") and all(
            "results" in report["inputs"][f"text_case/{k}"] for k, _ in text_case.fixtures()):
        text_case.compare({key: Image.open(work / "text_case" / key / "actual.png").convert("RGB")
                           for key, _ in text_case.fixtures()})
        report["literalComparison"] = True
    if name == "details-content-inherit":
        from details_content import verify_inheritance
        verify_inheritance(work / name, mode)
    if name in paints:
        with visual_policy.replay(report["inputs"][name], goldens().get(name)):
            paints[name](mode)
    if name.startswith("placeholder/") and not report.get("aliasComparison") and all(
            (work / "placeholder" / key / f"{mode}-blur.png").is_file()
            for key in ("standard", *placeholder.SPELLINGS)):
        placeholder.compare_aliases(work / "placeholder", mode)
        report["aliasComparison"] = True
    info = report["inputs"][name]
    for file, sha in info["files"].items():
        require(digest((work / name / file).read_bytes()) == sha, (name, file, "changed source"))


def individual(cli, inputs, cases, engine, work, paints, report):
    # Equal-coverage control: one full development CLI + one Preview per fixture.
    for item in inputs:
        name = item["id"]
        report["active"] = name
        # Stable, unique entry per case lets Cargo reuse each control across trials.
        entry = work.parent / "controls" / name
        entry.mkdir(exist_ok=True, parents=True)
        for src in map(Path, item["files"]):
            (entry / src.name).write_bytes(src.read_bytes())
        args = [cli, "test", entry / "App.rv", "--scenario", item["scenario"], "--engine", engine, "--json"]
        if item["theme"]:
            args += ["--theme", item["theme"]]
        child = subprocess.run(args, env=dict(os.environ, RUVUE_DEV_HOST="required"),
                               capture_output=True, timeout=900)
        require(not child.returncode, (name, child.stderr[-600:], child.stdout[:500]))
        if name == "computed":
            computed.check_warnings("individual", child.stderr.decode().splitlines())
        data = json.loads(child.stdout)
        behavior = cases[name]["behavior"]
        require(data["behavior"] == behavior, name)
        verify_steps(data, json.loads(Path(item["scenario"]).read_bytes()),
                     "native",
                     "rust-view" if behavior == "rust" else "shared")
        report["inputs"][name]["results"] = data["steps"]
        report["hosts"].append(data["hostCache"])
        check_output(name, work, paints, report, "individual")


def offline_env(work, engine, mode):
    env = dict(os.environ, RUVUE_PREPARE_OFFLINE=engine, RUVUE_DEV_HOST=mode)
    pool = work.parent.parent / "fp-pool"
    if env.get("RUVUE_FP") == "1" and pool.is_dir():
        env["RUVUE_VERIFIED_POOL"] = str(pool)
    return env


def preserve(report, hosts):
    if os.getenv("RUVUE_FP") == "1" and report.get("mode") == "seal":
        from ci_fingerprint import stage_hosts
        stage_hosts(hosts)


def prepare_pack(cli, inputs, slot, work, engine, target=None):
    request = dict(slot=str(slot), cases=inputs)
    if target:
        request["target"] = target
    run = subprocess.run([cli, "--json"], input=encode(request), capture_output=True,
                         env=offline_env(work, engine, "off" if target else "required"), timeout=1800)
    require(not run.returncode, (run.stdout[:700], run.stderr[-500:]))
    pack = json.loads(run.stdout)
    require(pack["ok"] and len(inputs) == len(pack["cases"])
            and set(pack["cases"]) == {item["id"] for item in inputs}, "Changed document inventory")
    return pack, run.stderr


def replay(cli, inputs, cases, engine, slot, work, paints, report, prefix=""):
    report["active"] = "prepare"
    start = time.monotonic()
    pack, stderr = prepare_pack(cli, inputs, slot, work, engine)
    report["prepareSeconds"] = time.monotonic() - start
    (work / (prefix + "compiler.log")).write_bytes(stderr)
    if "computed" in cases:
        computed.check_warnings("prepare", stderr.decode().splitlines())
    groups = defaultdict(list)
    for item in inputs:
        name = item["id"]
        entry = pack["cases"][name]
        frame = entry["frame"]
        behavior = cases[name]["behavior"]
        expected = "native"
        require(entry["behavior"] == behavior and entry["engine"] == frame["view"]["engine"] == expected
                and entry["requiresVm"] is (expected != "native"), (name, behavior, entry["behavior"]))
        require(frame["options"]["scenario"] == item["scenario"] and
                frame["options"].get("theme") == item["theme"], name)
        groups[frame["host"]].append(name)
    hosts = {h["host"]: h for h in pack["hosts"]}
    require(len(hosts) == len(pack["hosts"]) and set(hosts) == set(groups), "Wrong host inventory")
    report["hosts"] = pack["hosts"]
    preserve(report, pack["hosts"])
    start = time.monotonic()
    with (work / (prefix + "trace.jsonl")).open("wb") as trace:
        for host, names in groups.items():
            report["active"] = names
            binary = Path(hosts[host]["executable"])
            frames = [pack["cases"][name]["frame"] for name in names]
            def validate(idx, result):
                name = names[idx]
                steps = json.loads((work / name / "steps.json").read_bytes())
                try:
                    verify_actions(result, steps)
                except (ValueError, RuntimeError) as error:
                    raise RuntimeError(f"{name}: {error}") from error
                report["inputs"][name]["results"] = result["steps"]

            status = batch(binary, frames, None, range(len(names)), trace, host, validate=validate)
            hosts[host].update(status, cases=names)
    report["replaySeconds"] = time.monotonic() - start
    for name in cases:
        report["active"] = name
        paired = report.get("mode") == "seal"
        check_output(name, work, paints, report, "required" if paired else "batch")


def cohorts(inputs, cases):
    rust = [i for i in inputs if cases[i["id"]]["behavior"] == "rust"]
    # Preserve the existing release chunks when extending the interaction suite.
    def cohort(item):
        spec = cases[item["id"]]
        if spec.get("unclipped"):
            return 3
        return {"scenario": 1, "series": 2, "pixels": 3, "multi": 4}.get(spec["runner"], 0)

    rust.sort(key=cohort)
    for target in ("static", "rust"):
        selected = rust if target == "rust" else [i for i in inputs if cases[i["id"]]["behavior"] == target]
        yield target, selected


def chunks(inputs):
    for offset in reversed(range(0, len(inputs), 8)):
        yield offset, inputs[offset:offset + 8]


def generated_hosts(cli, inputs, slot, work, paints, report, target):
    engine = "native"
    profile = "release" if target == "rust" else "dev"
    # Limit peak compiler memory. Each generated main starts in a fresh process.
    for offset, chunk in chunks(inputs):
        report["active"] = [item["id"] for item in chunk]
        start = time.monotonic()
        pack, stderr = prepare_pack(cli, chunk, slot, work, "native", target)
        (work / f"{target}-{offset}.log").write_bytes(stderr)
        host, = pack["hosts"]
        require(host["cache"]["profile"] == profile and host["cache"]["engine"] == engine, host)
        preserve(report, [host])
        report["hosts"].append(dict(host, cases=report["active"], target=target))
        timing = dict(prepare=time.monotonic()-start, cases={})
        report.setdefault("packs", []).append(timing)
        def execute(entry):
            index, item = entry
            name = item["id"]
            record = pack["cases"][name]
            frame = record["frame"]
            opts = frame["options"]
            require(record["behavior"] == target and record["engine"] == engine
                    and record["requiresVm"] is False and frame["index"] == index
                    and opts["scenario"] == item["scenario"] and opts.get("theme") == item["theme"], name)
            begin = time.monotonic()
            with subprocess.Popen([host["executable"], json.dumps(opts, ensure_ascii=False)],
                                  cwd=work / name, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                  env=dict(os.environ, RUVUE_STATIC_CASE=str(index))) as child:
                spawned = time.monotonic()
                try:
                    stdout, stderr = child.communicate(timeout=120)
                except BaseException:
                    child.kill()
                    child.communicate()
                    raise
                finished = time.monotonic()
                require(not child.returncode, (name, stderr[-500:]))
            result = json.loads(stdout)
            verify_actions(result, json.loads(Path(item["scenario"]).read_bytes()))
            return name, result, dict(spawn=spawned-begin, run=finished-spawned,
                                      actions=time.monotonic()-finished)

        # Distinct directories and fresh processes. Keep paint callbacks and
        # cross-case checks sequential, in the original reverse pack order.
        workers = 3 if os.getenv("RUVUE_PART") == "batch" else 1
        start = time.monotonic()
        with ThreadPoolExecutor(max_workers=workers) as executor:
            results = list(executor.map(execute, enumerate(reversed(chunk))))
        timing.update(execution=time.monotonic()-start, workers=workers)
        for name, result, metrics in results:
            start = time.monotonic()
            report["inputs"][name]["results"] = result["steps"]
            check_output(name, work, paints, report, "off" if report.get("mode") == "seal" else "static-rust")
            metrics["screenshotsAndChecks"] = time.monotonic()-start
            timing["cases"][name] = metrics
        timing["seconds"] = timing["execution"] + timing["prepare"] + sum(
            m["screenshotsAndChecks"] for m in timing["cases"].values())


def compare_paths(report):
    """Count semantic assertions separately. Equal pixels do not waive an oracle."""
    counts = defaultdict(int)
    identical = frames = logic_only = 0
    for name, primary in report["inputs"].items():
        generated = report["generated"]["inputs"][name]
        checks = [generated]
        for other in checks:
            require(all(other[k] == primary[k] for k in ("results", "scenario", "files", "theme")),
                    (name, "different logical trace"))
            require(other["pixels"].keys() == primary["pixels"].keys(), (name, "different frame inventory"))
        for step in primary["results"]:
            if step["action"].startswith("assert"):
                counts[step["action"]] += 1
        logic_only += not primary["pixels"]
        for frame, sha in primary["pixels"].items():
            frames += 1
            identical += all(other["pixels"][frame] == sha for other in checks)
    return dict(assertions=dict(counts), noScreenshots=logic_only, frames=frames,
                identicalAcrossPaths=identical)


NEGATIVE_CASES = ("resolution", "viewport_axes/live")


def negative_checks(release, cases, out, work):
    results = {}
    for name in NEGATIVE_CASES:
        if name not in cases:
            continue
        fixture = out / "negative" / name
        fixture.mkdir(exist_ok=True, parents=True)
        data = (work / name / "App.rv").read_bytes()
        (fixture / "App.rv").write_bytes(data)
        modes = {}
        for mode in ("required", "off"):
            start = time.monotonic()
            result = reject_zero_width(release, fixture, mode)
            modes[mode] = dict(result, seconds=time.monotonic()-start)
        results[name] = dict(source=digest(data), modes=modes)
    return results


def validate_negatives(results, cases, work):
    require(set(results) == set(NEGATIVE_CASES).intersection(cases), "Wrong rejection inventory")
    for name, proof in results.items():
        require(proof["source"] == digest((work / name / "App.rv").read_bytes())
                and set(proof["modes"]) == {"required", "off"}, ("Wrong rejection inputs", name))
        for check in proof["modes"].values():
            require(check["code"] != 0 and check["action"] == "setViewport"
                    and "Invalid viewport width" in check["message"], ("Wrong rejection", name))


def seal(cli, release, inputs, cases, out, work, paints, report):
    """Share one Chrome reference set across both engines and generated code."""
    diagnostics = time.monotonic()
    report.update(mode="seal", releaseCli=digest(release.read_bytes()))
    if browser_case.hosted() and "placeholder/standard" in cases:
        def prime(source, scenario, steps):
            # Use the same native software Preview binary in a disposable process.
            item = dict(id="font-prime", files=[str(source)], scenario=str(scenario), theme=None)
            pack, _ = prepare_pack(cli, [item], out / "slot", work, "native")
            host, = pack["hosts"]
            frame = pack["cases"][item["id"]]["frame"]
            require(frame["host"] == host["host"] and frame["view"]["engine"] == "native"
                    and frame["options"]["scenario"] == str(scenario), "Wrong font prime host")
            with (source.parent / "trace.jsonl").open("wb") as trace:
                batch(Path(host["executable"]), [frame], None, [0], trace, host["host"],
                      validate=lambda _, result: verify_actions(result, steps))
            report["primeCache"] = host["cache"]
        pooled = os.getenv("RUVUE_PART") == "batch" and (out.parent / "fp-pool").is_dir()
        report["fontPrime"] = prime_editor_font(cli, work, prime if pooled else None)
    report["fontPrimeSeconds"] = time.monotonic()-diagnostics
    checksum = os.getenv("RUVUE_NEGATIVE_RECEIPT") if os.getenv("RUVUE_PART") == "batch" else None
    if checksum:
        data = (out.parent / "negative.json").read_bytes()
        require(digest(data) == checksum, "Rejection receipt changed")
        results = json.loads(data)["results"]
    else:
        results = negative_checks(release, cases, out, work)
    validate_negatives(results, cases, work)
    report.update(rejections=list(results), negativeChecks=results)
    if "computed" in cases:
        for action in ("check", "emit"):
            child = subprocess.run([release, action, "App.rv"], cwd=work / "computed",
                                   capture_output=True, check=True)
            computed.check_warnings(action, child.stderr.decode().splitlines())

    def clear(names):
        for name in names:
            folder = work / name
            steps = json.loads((folder / "steps.json").read_bytes())
            for step in steps:
                if "screenshot" in step:
                    path = Path(step["screenshot"])
                    require(path.parent == folder and path.suffix == ".png", (name, path))
                    path.unlink(missing_ok=True)

    if any(name.startswith("disclosure/") for name in cases):
        disclosure.check_diagnostics(release, work / "disclosure")
    if "progress" in cases:
        from progress import check_diagnostics
        check_diagnostics(release, work / "progress")
    for name in ("contents", "contents-grid"):
        if name in cases:
            from contents import check_diagnostics
            check_diagnostics(release, work / name)
    report["diagnosticsSeconds"] = time.monotonic()-diagnostics
    replay(cli, inputs, cases, "native", out / "slot", work, paints, report)
    def pending(name):
        return {k: v for k, v in report["inputs"][name].items() if k not in ("results", "pixels", "visual")}

    shared = {k: Path(host["executable"]).resolve() for host in report["hosts"] for k in host["cases"]}
    clear(cases)
    generated = report["generated"] = dict(mode="seal", hosts=[], inputs={k: pending(k) for k in report["inputs"]})
    for target, selected in cohorts(inputs, cases):
        generated_hosts(cli, selected, out / "static-slot", work, paints, generated, target)
    require(sum(len(h["cases"]) for h in generated["hosts"]) == len(inputs), "Incomplete generated batch")
    for host in generated["hosts"]:
        for name in host["cases"]:
            require(Path(host["executable"]).resolve() != shared[name], name)
    report["pathComparison"] = compare_paths(report)
    require(digest(release.read_bytes()) == report["releaseCli"], "Release CLI changed")


def early_inputs(cases, work, report, checksum):
    seed = work.parent.parent / "css-seed"
    raw = (seed / "references.json").read_bytes()
    require(digest(raw) == checksum, "Corrupt Chrome preparation receipt")
    receipt = json.loads(raw)
    expected = {k for k, spec in cases.items() if spec["runner"] in ("relations", "series", "scenario")}
    require(receipt["chrome"] == report["chrome"] and receipt["profile"] == report["visualProfile"]
            and set(receipt["inputs"]) == expected, "Changed Chrome inputs")
    inputs = []
    for name, info in receipt["inputs"].items():
        source, out = seed / name, work / name
        out.mkdir(parents=True)
        for filename, sha in {**info["files"], **info["chrome"]}.items():
            require(Path(filename).name == filename, "Invalid seed filename")
            data = (source / filename).read_bytes()
            require(digest(data) == sha, (name, filename, "reference drift"))
            (out / filename).write_bytes(data)
        steps = json.loads((source / "steps.json").read_bytes())
        for step in steps:
            if "screenshot" in step:
                path = Path(step["screenshot"])
                require(path.parent == source and path.suffix == ".png", (name, path))
                step["screenshot"] = str(out / path.name)
        require(info["scenario"] == digest(encode(steps).replace(encode(str(out))[1:-1], b"$CASE"))
                and info["steps"] == len(steps) == cases[name]["steps"]
                and info["behavior"] == cases[name]["behavior"], (name, "scenario drift"))
        scenario = out / "steps.json"
        scenario.write_bytes(encode(steps))
        files = [out / "App.rv", *sorted(out.glob("*.css"))]
        inputs.append(dict(id=name, files=list(map(str, files)), scenario=str(scenario), theme=info["theme"]))
        report["inputs"][name] = info
    report["earlyCases"] = len(inputs)
    report["seedSeconds"] = receipt["seconds"]
    return inputs


def browser_inputs(browser_path, cases, work, report, checksum=None):
    browser_path = browser_path.resolve(strict=True) if any(v["browser"] for v in cases.values()) else None
    with chrome(browser_path, raster=True) as browser:
        report["localWarp"] = browser_case.local_warp()
        report["visualProfile"] = browser_case.PROFILE if browser_case.hosted() else None
        report["chrome"] = browser.version if browser else None
        early = early_inputs(cases, work, report, checksum) if checksum else []
        pending = {k: spec for k, spec in cases.items() if k not in report["inputs"]}
        # Use the same software path as standalone layout scenarios.
        # Composited text can dither currentColor on its own background.
        layout = None
        if browser and browser_case.hosted() and any(v["runner"] == "scenario" for v in pending.values()):
            layout = browser.browser_type.launch(executable_path=browser_path)
        try:
            inputs, paints = prepare_inputs(browser, pending, work, report, layout)
            if early:
                by_name = {item["id"]: item for item in early + inputs}
                inputs = [by_name[k] for k in cases]
                report["inputs"] = {k: report["inputs"][k] for k in cases}
        finally:
            if layout:
                layout.close()
    return inputs, paints


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path, nargs="?")
    parser.add_argument("--browser", type=Path)
    parser.add_argument("--prefer-baseline", action="store_true")
    parser.add_argument("--baseline", type=Path, help="Strict offline replay of a complete visual manifest")
    parser.add_argument("--case", action="append")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--engine", choices=["native"], default="native")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--individual", action="store_true")
    mode.add_argument("--seal", type=Path, metavar="RELEASE_CLI")
    mode.add_argument("--static-rust", action="store_true")
    parser.add_argument("--receipt", type=Path)
    parser.add_argument("--out", type=Path, default=ROOT / "target/css-batch")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Python assertions must be enabled")
    cases, isolated = plan(args.case)
    if args.static_rust:
        cases = {k: v for k, v in cases.items() if v["behavior"] == "rust"}
        require(cases, "No Rust fixtures")
    if args.list:
        print(json.dumps(dict(cases=cases, isolated=isolated), indent=2))
        return
    import reference
    if args.prefer_baseline and reference.prefer_baseline():
        args.browser, args.baseline = None, reference.BASE
    if not args.cli or not (args.browser or args.baseline):
        parser.error("Pass a debug CLI and --browser or --baseline")
    if args.baseline and args.browser:
        parser.error("Choose either a live browser or a baseline")
    start = time.monotonic()
    cli = args.cli.resolve(strict=True)
    out = args.out.resolve()
    out.mkdir(exist_ok=True, parents=True)
    work = Path(tempfile.mkdtemp(dir=out, prefix="run-"))
    renderer = Path(os.environ.get("RUVIS_PATH", LOCAL))
    report = dict(platform=sys.platform, renderer=source_revision(renderer), lock=digest((ROOT / "Cargo.lock").read_bytes()),
                  dirty=bool(subprocess.check_output(["git","status","--porcelain"], cwd=ROOT)),
                  status="failed", engine="native" if args.static_rust else args.engine, inputs={}, hosts=[], isolated=isolated,
                  mode="static-rust" if args.static_rust else "individual" if args.individual else "batch", cli=digest(cli.read_bytes()),
                  revision=subprocess.check_output(["git","rev-parse","HEAD"],cwd=ROOT,text=True).strip())
    print(work, flush=True)
    try:
        checksum = os.getenv("RUVUE_BATCH_REFERENCES") if args.seal and os.getenv("RUVUE_PART") == "batch" else None
        if args.baseline:
            os.environ.setdefault("RUVUE_VISUAL_PROFILE", browser_case.PROFILE)
            os.environ.setdefault("RUVUE_LOCAL_WARP", "10.0.19041.5794")
            # Replay the complete ordered oracle, even when running a selected native subset.
            inputs, paints = reference.prepare(sys.modules[__name__], plan([])[0], work, report, args.baseline)
            by_name = {item["id"]:item for item in inputs}
            inputs = [by_name[name] for name in cases]
            report["inputs"] = {name:report["inputs"][name] for name in cases}
            report["baseline"] = digest((args.baseline / "manifest.json").read_bytes())
        else:
            inputs, paints = browser_inputs(args.browser, cases, work, report, checksum)
        report["referenceSeconds"] = time.monotonic() - start
        if args.seal:
            seal(cli, args.seal.resolve(strict=True), inputs, cases, out, work, paints, report)
            if browser_case.hosted() and not args.case and os.getenv("GITHUB_ACTIONS") != "true":
                from ci_evidence import visual_receipts
                visual_receipts(report, visual_baseline())
        elif args.static_rust:
            generated_hosts(cli, inputs, out / "static-slot", work, paints, report, "rust")
        elif args.individual:
            individual(cli, inputs, cases, args.engine, work, paints, report)
        else:
            replay(cli, inputs, cases, args.engine, out / "slot", work, paints, report)
        require(digest(cli.read_bytes()) == report["cli"], "CLI changed during batch")
        require(source_revision(renderer) == report["renderer"], "Ruvis changed during batch")
        report.pop("active")
        report["status"] = "passed"
        report["steps"] = sum(row["steps"] for row in report["inputs"].values())
    except Exception as error:
        report["error"] = str(error)[:1200]
        raise
    finally:
        report["referencePixels"] = visual_policy.reference_rgb.stats
        report["seconds"] = time.monotonic() - start
        (work / "report.json").write_text(json.dumps(report, indent=2), encoding="utf8")
        total_hosts = sum(len(part.get("hosts", [])) for part in
                          (report, report.get("generated", {})))
        print(report["status"], len(report["inputs"]), "cases", total_hosts, "hosts",
              round(report["seconds"], 3), "s")
    if args.baseline and not args.receipt and report["status"] == "passed" and not os.getenv("CI"):
        for frame in work.rglob("*.png"):
            if frame.parent != work / "font-prime" and not frame.name.startswith("raw-"):
                frame.unlink()
    if args.receipt:
        with args.receipt.open("x", encoding="utf8") as stream:
            json.dump(dict(directory=str(work)), stream)


if __name__ == "__main__":
    main()
