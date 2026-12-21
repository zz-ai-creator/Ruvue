"""Stateless CSS batch pilot. See README.md for the two independent comparisons."""

import argparse
import hashlib
import json
import os
import random
import statistics
import sys
import time
from contextlib import ExitStack
from pathlib import Path

from build import HERE, ROOT, prepare
from hosts import (
    PHASES,
    SIZE,
    Chrome,
    check_pixels,
    native,
    native_image,
    read_frames,
    receive,
    resources,
    send,
)
from playwright.sync_api import sync_playwright

sys.path.insert(0, str(HERE.parent))
import alignment
import flex_keywords
import grid_implicit
import grid_keywords
import grid_lines
import grid_named
from paint_triplet import browser_source, native_source

FAMILIES = (grid_keywords, grid_lines, grid_implicit, grid_named, flex_keywords, alignment)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def case(index):
    module = FAMILIES[index % len(FAMILIES)]
    css = module.css
    if index >= len(FAMILIES):
        # Intentional colour variations stress isolation; these are not new property tests.
        if css.count("background:blue") != 1:
            raise ValueError("Review variant generation for " + module.__name__)
        css = css.replace("background:blue", f"background:#{index * 2654435761 & 0xFFFFFF:06x}")
    return native_source(module.markup, css), browser_source(module.markup, css)


def summary(values):
    return {"median": statistics.median(values), "p95": sorted(values)[int(0.95 * len(values))]}


def write(path, data):
    path.write_text(json.dumps(data, indent=2), encoding="utf8")


def orders(count, seed):
    ids = list(range(count))
    shuffled = ids.copy()
    random.Random(seed).shuffle(shuffled)
    return {"forward": ids, "reverse": ids[::-1], "random": shuffled}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--count", type=int, default=len(FAMILIES))
    parser.add_argument("--seed", type=int, default=20261221)
    parser.add_argument("--out", type=Path, default=ROOT / "target/css-batch")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument(
        "--static", action="store_true", help="Include one static Rust pass over the original cases"
    )
    modes.add_argument(
        "--control", action="store_true", help="Calibrate with a fresh Ruvue process for every input"
    )
    modes.add_argument(
        "--verify-control", action="store_true", help="Verify three orders against the calibration"
    )
    parser.add_argument("--browser", type=Path)
    args = parser.parse_args()
    if not __debug__ or not len(FAMILIES) <= args.count <= 100000:
        parser.error(f"Use normal Python and {len(FAMILIES)} to 100000 loads")
    if args.static and args.count != len(FAMILIES):
        parser.error("Static verification covers only the original cases")
    path = args.out.resolve()
    path.mkdir(exist_ok=True, parents=True)
    output = path / ("control.json" if args.control else "report.json")
    report = {
        "status": "preparing",
        "seed": args.seed,
        "completed": 0,
        "orders": {},
        "static": {},
        "resources": [],
    }
    write(output, report)
    start = time.perf_counter()
    try:
        execute(args, path, report)
        report.update(status="passed")
    except BaseException as e:
        report.update(status="failed", error=str(e))
        raise
    finally:
        report["total_seconds"] = time.perf_counter() - start
        write(output, report)
    print("Passed", report["completed"], "loads in", round(report["seconds"], 2), "s", flush=True)


def execute(args, path, report):
    folder = path / ("combined-build" if args.static else "build")
    build_trace = path / "build.trace"
    build_trace.write_bytes(b"")
    env = dict(os.environ, RUVUE_DEV_ROOT=str(ROOT), TRACE_FILE=str(build_trace))
    cli = args.cli.resolve(strict=True)
    cases = [case(i) for i in range(args.count)]
    identities = [sha(s.encode()) for s, _ in cases]
    if len(set(identities)) != len(cases):
        raise RuntimeError("Expected distinct inputs")
    start = time.perf_counter()
    exe = prepare(cli, folder, [s for s, _ in cases[: len(FAMILIES)]], env, args.static)
    seconds = time.perf_counter() - start
    links = build_trace.read_text().splitlines().count("ruvue_css_batch true false")
    if links > 1:
        raise RuntimeError("Expected at most one test binary link")
    fingerprint = {
        "count": len(cases),
        "inputs": sha("".join(identities).encode()),
        "exe": sha(exe.read_bytes()),
        "cli": sha(cli.read_bytes()),
    }
    report.update(
        identity=fingerprint,
        build_seconds=seconds,
        batch_links=links,
        status="running",
        verify_control=args.verify_control,
        include_static=args.static,
        fixtures=[module.__name__ for module in FAMILIES],
    )
    print(f"Prepared {exe.name} in {seconds:.2f}s with {links} host links", flush=True)
    trace = path / "execution.trace"
    trace.write_bytes(b"")
    env["TRACE_FILE"] = str(trace)
    if args.control:
        start = time.perf_counter()
        digests = []
        for i, (source, _) in enumerate(cases):
            with native(exe, folder, env) as host:
                send(host, source)
                frames, _, _ = receive(host, 0)
                digests.append(sha(frames))
            if (i + 1) % 100 == 0:
                print("Independent starts", i + 1, flush=True)
        report.update(digests=digests, completed=len(digests), seconds=time.perf_counter() - start)
    else:
        expected = None
        if args.verify_control:
            expected = control_digests(path / "control.json", fingerprint)
        run(args, cases, exe, folder, path, env, report, expected)
    if trace.stat().st_size or sha(exe.read_bytes()) != fingerprint["exe"]:
        raise RuntimeError("Compiler invocation or binary change during batch")
    if report["completed"] != (3 if args.verify_control else 1) * len(cases):
        raise RuntimeError("Incomplete batch")
    if args.static and len(report["static"]) != len(FAMILIES):
        raise RuntimeError("Incomplete static verification")
    report.update(rustc_invocations=0)


def control_digests(path, identity):
    control = json.loads(path.read_bytes())
    if (
        control.get("status") != "passed"
        or control.get("identity") != identity
        or len(control.get("digests", [])) != identity["count"]
    ):
        raise RuntimeError("Run --control again against these inputs and this test binary")
    return control["digests"]


def run(args, cases, exe, folder, path, env, report, expected):
    with ExitStack() as stack:
        pw = stack.enter_context(sync_playwright())
        opts = (
            {"executable_path": args.browser.resolve(strict=True)}
            if args.browser
            else {"channel": "chrome"}
        )
        browser = pw.chromium.launch(**opts)
        stack.callback(browser.close)
        chrome = Chrome(browser)
        host = stack.enter_context(native(exe, folder, env))
        report.update(chrome=browser.version, chrome_pid=chrome.pid, native_pid=host.pid)
        static = [read_frames(host) for _ in FAMILIES] if args.static else []
        first = {}
        sequence = 0

        def snapshot():
            if chrome.browser_pid() != chrome.pid or host.poll() is not None:
                raise RuntimeError("Shell exited or restarted")
            report["resources"].append(
                {
                    "completed": report["completed"],
                    "native": resources(host.pid),
                    "chrome": resources(chrome.pid, True),
                    "dom": chrome.cdp.send("Memory.getDOMCounters"),
                }
            )
            write(path / "report.json", report)

        def load(index, label):
            nonlocal sequence
            source, html = cases[index]
            result_dir = path / "failures" / f"{label}-{index}"
            begin = time.perf_counter()
            send(host, source)
            web = chrome.render(html)
            captured = time.perf_counter()
            frames, compile_us, native_us = receive(host, sequence)
            sequence += 1
            if expected is not None and sha(frames) != expected[index]:
                for i, phase in enumerate(PHASES):
                    result_dir.mkdir(parents=True, exist_ok=True)
                    native_image(frames, i).save(result_dir / (phase + ".png"))
                raise RuntimeError(f"Fresh-process comparison failed: {label} {index}")
            for i, phase in enumerate(PHASES):
                check_pixels(native_image(frames, i), web[i], result_dir / phase)
            web_hash = sha(b"".join(im.tobytes() for im in web))
            if first.setdefault(index, web_hash) != web_hash:
                raise RuntimeError(f"Chrome order dependence: {label} {index}")
            if label == "forward" and args.static:
                reference = static[index]
                for i, phase in enumerate(PHASES):
                    check_pixels(
                        native_image(frames, i),
                        native_image(reference, i),
                        result_dir / ("static-" + phase),
                        [(0, 0, *SIZE)],
                    )
                report["static"][FAMILIES[index].__name__] = sha(reference)
            return {
                "wall_ms": (time.perf_counter() - begin) * 1000,
                "chrome_ms": (captured - begin) * 1000,
                "native_ms": native_us / 1000,
                "compile_ms": compile_us / 1000,
            }

        for i in range(len(FAMILIES) if args.verify_control else 1):
            load(i, "warm")
        print("Warm shells", host.pid, chrome.pid, flush=True)
        snapshot()
        start = time.perf_counter()
        schedule = orders(len(cases), args.seed) if args.verify_control else {"forward": range(len(cases))}
        for label, order in schedule.items():
            samples = []
            for index in order:
                samples.append(load(index, label))
                report["completed"] += 1
                if report["completed"] % 100 == 0:
                    snapshot()
                    print(
                        label,
                        report["completed"],
                        "loads",
                        round(time.perf_counter() - start, 2),
                        "s",
                        flush=True,
                    )
            report["orders"][label] = {k: summary([r[k] for r in samples]) for k in samples[0]}
        report["seconds"] = time.perf_counter() - start
        snapshot()
        chrome.cdp.send("HeapProfiler.collectGarbage")
        report["chrome_after_gc"] = {
            "tree": resources(chrome.pid, True),
            "dom": chrome.cdp.send("Memory.getDOMCounters"),
        }
        write(path / "chrome-digests.json", [first[i] for i in range(len(cases))])


if __name__ == "__main__":
    main()
