"""Measure a Release desktop probe. Timestamps stop at the host callback after submission."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import threading
import time

import psutil


COUNTS = dict(idle=0, scroll=166, edit=100, batch=100, blocked=1, recovery=1)
FRAME_MS = 1000 / 60
BUDGETS = dict(scroll=FRAME_MS, edit=FRAME_MS, batch=50)
DISTRIBUTIONS = ("latencyMs", "intervalMs", "presentMs", "damagePixels")
RESOURCES = ("durationMs", "cpuMs", "cpuPercent", "rssBytes", "privateBytes")


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def number(value):
    return type(value) in (float, int) and math.isfinite(value) and value >= 0


def distribution(values):
    """Use nearest rank for P95. Single actions have no frame interval."""
    values = sorted(values)
    if not values:
        return None
    return dict(n=len(values), p50=statistics.median(values),
                p95=values[math.ceil(.95 * len(values)) - 1], maximum=values[-1])


def phase_stats(samples):
    intervals = [b["atMs"] - a["atMs"] for a, b in zip(samples, samples[1:])]
    submissions = [s.get("submissions") for s in samples]
    observed = sum(submissions) if submissions and None not in submissions else None
    return dict(observedSubmissions=observed,
                latencyMs=distribution(s["ms"] for s in samples),
                intervalMs=distribution(intervals),
                presentMs=distribution(s["presentMs"] for s in samples),
                damagePixels=distribution(s["pixels"] for s in samples),
                actionsOver16ms=sum(s["ms"] > FRAME_MS for s in samples),
                intervalsOver16ms=sum(t > FRAME_MS for t in intervals))


def nominal_refresh(pid):
    """Windows display setting for the probe's largest visible client area.

    A reported mode is not a scan-out timestamp. Device names and window
    handles stay local to this lookup. Unknown and default modes return None.
    """
    if os.name != "nt":
        return None

    import ctypes as c
    from ctypes import wintypes as w

    class MonitorInfo(c.Structure):
        _fields_ = [("size", w.DWORD), ("screen", w.RECT), ("work", w.RECT),
                    ("flags", w.DWORD), ("device", w.WCHAR * 32)]

    user = c.WinDLL("user32")
    gdi = c.WinDLL("gdi32")
    callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    user.EnumWindows.argtypes = [callback, w.LPARAM]
    user.GetWindowThreadProcessId.argtypes = [w.HWND, c.POINTER(w.DWORD)]
    user.IsWindowVisible.argtypes = [w.HWND]
    user.GetClientRect.argtypes = [w.HWND, c.POINTER(w.RECT)]
    user.MonitorFromWindow.argtypes = [w.HWND, w.DWORD]
    user.MonitorFromWindow.restype = w.HMONITOR
    user.GetMonitorInfoW.argtypes = [w.HMONITOR, c.POINTER(MonitorInfo)]
    gdi.CreateDCW.argtypes = [w.LPCWSTR, w.LPCWSTR, w.LPCWSTR, c.c_void_p]
    gdi.CreateDCW.restype = w.HDC
    gdi.GetDeviceCaps.argtypes = [w.HDC, c.c_int]
    gdi.DeleteDC.argtypes = [w.HDC]
    windows = []

    @callback
    def visit(hwnd, _):
        owner = w.DWORD()
        user.GetWindowThreadProcessId(hwnd, c.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd):
            rect = w.RECT()
            if user.GetClientRect(hwnd, c.byref(rect)) and rect.right and rect.bottom:
                windows.append((rect.right * rect.bottom, hwnd))
        return True

    if not user.EnumWindows(visit, 0) or not windows:
        return None
    monitor = user.MonitorFromWindow(max(windows)[1], 0)
    info = MonitorInfo()
    info.size = c.sizeof(info)
    if not monitor or not user.GetMonitorInfoW(monitor, c.byref(info)):
        return None
    dc = gdi.CreateDCW(info.device, info.device, None, None)
    if not dc:
        return None
    try:
        hz = gdi.GetDeviceCaps(dc, 116)  # VREFRESH
        return hz if hz > 1 else None
    finally:
        gdi.DeleteDC(dc)


def read_process(process):
    try:
        with process.oneshot():
            cpu = process.cpu_times()
            memory = process.memory_info()
    except psutil.NoSuchProcess:
        # The window may close between the last sample and the done marker.
        return None
    return dict(cpu=cpu.user + cpu.system, rssBytes=memory.rss,
                privateBytes=getattr(memory, "private", None),
                peakRssBytes=getattr(memory, "peak_wset", None),
                peakPrivateBytes=getattr(memory, "peak_pagefile", None))


def resources(start, end):
    before, after = start[1], end[1]
    wall = end[0] - start[0]
    seconds = after["cpu"] - before["cpu"] if before and after else None
    return dict(durationMs=wall * 1000,
                cpuMs=seconds * 1000 if seconds is not None else None,
                cpuPercent=seconds * 100 / wall if seconds is not None and wall > 0 else None,
                rssBytes=after["rssBytes"] if after else None,
                privateBytes=after["privateBytes"] if after else None)


def validate_ready(data, engine, renderer):
    require(data["debug"] is False, "Expected a Release build")
    require(data["engine"] == engine and data["renderer"] == renderer,
            "Unexpected engine or renderer")
    require((data["width"], data["height"], data["scale"]) == (800, 600, 1),
            "Expected an 800 x 600 desktop window at 1x")
    require(number(data["readyMs"]), "Invalid readiness timestamp")
    gpu = data["gpu"]
    if renderer == "gles":
        require(isinstance(gpu, str) and "Direct3D11" in gpu
                and not any(tag in gpu.lower() for tag in ("warp", "microsoft basic", "swiftshader")),
                f"Expected hardware ANGLE D3D11, got {gpu!r}")
    else:
        require(gpu is None, "Unexpected GPU on the software path")


def collect(lines, snapshot, started, engine, renderer, refresh=lambda: None):
    """Read exactly one ready, ordered phases with complete samples, and one done."""
    ready = done = previous = current = None
    phases = {}
    sequence = iter(COUNTS)
    peaks = {"peakRssBytes": None, "peakPrivateBytes": None}

    for line in lines:
        event = json.loads(line)
        kind = event["type"]
        require(done is None, "Output after completion")
        require(not event.get("fallback") and not event.get("gpuFallback"),
                "Renderer fallback during probe")
        if kind == "sample":
            require(current is not None and event["phase"] == current, "Unexpected sample")
            require(all(number(event[k]) for k in ("atMs", "presentMs", "ms"))
                    and event["atMs"] >= last_at, "Invalid sample timing")
            require(type(event["pixels"]) is int and event["pixels"] > 0,
                    f"No damage during {current}")
            if "submissions" in event:
                require(type(event["submissions"]) is int and event["submissions"] > 0,
                        "Expected at least one submission")
            if current == "blocked":
                require(event["workerStalled"] is True, "Handler did not overlap the wheel action")
            phases[current]["samples"].append(event)
            last_at = event["atMs"]
            continue

        now = snapshot()
        if now[1]:
            for key in peaks:
                value = now[1][key]
                if value is not None:
                    peaks[key] = max(value, peaks[key] or 0)
        if ready is None:
            require(kind == "ready", "Missing ready marker")
            validate_ready(event, engine, renderer)
            ready = event
            mode = refresh()
            launch = (now[0] - started) * 1000
            last_at = ready["readyMs"]
            continue

        if current:
            phase = phases[current]
            require(len(phase["samples"]) == COUNTS[current], f"Incomplete {current} phase")
            phase.update(resources(previous, now))
            phase.update(phase_stats(phase["samples"]))
        if kind == "phase":
            current = event["phase"]
            require(current == next(sequence, None) and current in COUNTS, "Unexpected phase")
            phases[current] = dict(samples=[])
            previous = now
        else:
            require(kind == "done" and len(phases) == len(COUNTS), "Incomplete desktop run")
            require(event["ok"] is True and (event["rows"], event["edits"]) == (100, 101),
                    "Application checks failed")
            done = event
    require(done is not None, "Window closed before completion")
    return dict(ready=ready, launchMs=launch, readyMs=ready["readyMs"], done=done,
                nominalRefreshHz=mode,
                phases=phases, **peaks)


def run(binary, engine, renderer, timeout):
    env = os.environ.copy()
    env.pop("RUVUE_TRACE", None)
    started = time.perf_counter()
    with subprocess.Popen([binary.resolve(), "--desktop-probe"], env=env,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          text=True, encoding="utf8") as child:
        watchdog = threading.Timer(timeout, child.kill)
        watchdog.start()
        try:
            process = psutil.Process(child.pid)
            result = collect(child.stdout, lambda: (time.perf_counter(), read_process(process)),
                             started, engine, renderer, lambda: nominal_refresh(child.pid))
            if child.wait() != 0:
                raise RuntimeError(f"Probe exited with code {child.returncode}")
            return result
        finally:
            watchdog.cancel()
            if child.poll() is None:
                child.kill()


def median(values):
    valid = [value for value in values if value is not None]
    return statistics.median(valid) if valid else None


def summarize(runs):
    summary = {k: median(r[k] for r in runs)
               for k in ("launchMs", "readyMs", "peakRssBytes", "peakPrivateBytes")}
    phases = {}
    for name in COUNTS:
        data = [r["phases"][name] for r in runs]
        stats = {k: median(p[k] for p in data) for k in RESOURCES}
        stats["resourceSamples"] = sum(p["cpuMs"] is not None for p in data)
        for key in DISTRIBUTIONS:
            values = [p[key] for p in data if p[key] is not None]
            stats[key] = dict(n=sum(v["n"] for v in values),
                              p50=median(v["p50"] for v in values),
                              p95=median(v["p95"] for v in values),
                              maximum=max(v["maximum"] for v in values)) if values else None
        for key in ("actionsOver16ms", "intervalsOver16ms"):
            stats[key] = sum(p[key] for p in data)
        views = [p["observedSubmissions"] for p in data]
        stats["observedSubmissions"] = sum(views) if None not in views else None
        phases[name] = stats
    budgets = {name: dict(targetMs=target, met=phases[name]["latencyMs"]["p95"] <= target)
               for name, target in BUDGETS.items()}
    return dict(**summary, processes=len(runs), phases=phases, budgets=budgets)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--engine", choices=["quickjs", "v8"], required=True)
    parser.add_argument("--renderer", choices=["software", "gles"], required=True)
    parser.add_argument("--workload", choices=["base", "fluent"], required=True)
    parser.add_argument("--runs", type=int, default=5, help="Warm launches after the first")
    parser.add_argument("--timeout", type=float, default=120, help="Seconds per process")
    parser.add_argument("--build-seconds", type=float, help="Separately measured build wall time")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.runs < 0 or not number(args.timeout) or args.timeout == 0:
        parser.error("Expected nonnegative runs and a positive timeout")
    if args.build_seconds is not None and not number(args.build_seconds):
        parser.error("Expected nonnegative build time")
    if args.out.resolve() == args.binary.resolve():
        parser.error("Output would overwrite the executable")

    # Avoid reading the whole file before the first launch. The OS cache may
    # already be warm; the first observation is not a controlled cold boot.
    initial = args.binary.stat()
    first = run(args.binary, args.engine, args.renderer, args.timeout)
    fingerprint = digest(args.binary)
    runs = []
    for _ in range(args.runs):
        record = run(args.binary, args.engine, args.renderer, args.timeout)
        require(record["ready"]["gpu"] == first["ready"]["gpu"], "Renderer changed across runs")
        require(record["nominalRefreshHz"] == first["nominalRefreshHz"],
                "Display mode changed across runs")
        runs.append(record)
    require(args.binary.stat().st_mtime_ns == initial.st_mtime_ns
            and digest(args.binary) == fingerprint, "Binary changed during measurement")
    report = dict(version=1, engine=args.engine, renderer=args.renderer, workload=args.workload,
                  nominalRefreshHz=first["nominalRefreshHz"],
                  gpu=first["ready"]["gpu"], harnessSha256=digest(Path(__file__)),
                  binaryBytes=initial.st_size, sha256=fingerprint, buildSeconds=args.build_seconds,
                  boundary="action enqueue to post-submit callback", frameBudgetMs=FRAME_MS,
                  summaryScope="warm" if runs else "first", first=first, runs=runs,
                  summary=summarize(runs or [first]))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n", encoding="utf8")
    print(json.dumps(report["summary"], indent=2))


if __name__ == "__main__":
    main()
