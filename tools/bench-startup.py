"""Interleaved Windows M1 runs. Wall timestamps align child main with parent launch."""
import argparse
import ctypes as c
from ctypes import wintypes as w
import json
import math
import os
from pathlib import Path
import statistics
import struct
import subprocess
import tempfile
import time

user = c.WinDLL("user32")
user.FindWindowExW.restype = w.HWND
user.FindWindowExW.argtypes = [w.HWND, w.HWND, w.LPCWSTR, w.LPCWSTR]
user.GetWindowThreadProcessId.argtypes = [w.HWND, c.POINTER(w.DWORD)]
user.IsWindowVisible.argtypes = [w.HWND]
user.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]


class ProcessMemory(c.Structure):
    _fields_ = [("cb", w.DWORD), ("faults", w.DWORD)] + [
        (name, c.c_size_t) for name in (
            "peak_working_set", "working_set", "peak_paged", "paged",
            "peak_nonpaged", "nonpaged", "pagefile", "peak_commit")
    ]


get_memory = c.WinDLL("psapi", use_last_error=True).GetProcessMemoryInfo
get_memory.argtypes = [w.HANDLE, c.POINTER(ProcessMemory), w.DWORD]
get_memory.restype = w.BOOL


def run(exe, trace, title="RV Explorer"):
    env = dict(os.environ, RUVUE_STARTUP_TRACE=str(trace))
    start = time.perf_counter_ns()
    epoch = time.time_ns()
    p = subprocess.Popen([exe], cwd=exe.parent, env=env, creationflags=subprocess.CREATE_NO_WINDOW,
                         stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    try:
        while time.perf_counter_ns() - start < 8_000_000_000 and p.poll() is None:
            h = None
            while h := user.FindWindowExW(None, h, None, title):
                pid = w.DWORD()
                user.GetWindowThreadProcessId(h, c.byref(pid))
                if pid.value != p.pid or not user.IsWindowVisible(h):
                    continue
                visible = time.perf_counter_ns() - start
                time.sleep(.12)
                deadline = time.monotonic() + 4
                while not trace.exists() and time.monotonic() < deadline:
                    time.sleep(.005)
                memory = ProcessMemory()
                memory.cb = c.sizeof(memory)
                if not get_memory(int(p._handle), c.byref(memory), memory.cb):
                    raise c.WinError(c.get_last_error())
                user.PostMessageW(h, 16, 0, 0)
                _, err = p.communicate(timeout=20)
                assert p.returncode == 0 and trace.exists(), (exe, err)
                data = {}
                for line in (trace.read_text() + err.decode(errors="replace")).splitlines():
                    key, _, val = line.partition("=")
                    if key.endswith("_ns") and val.isdecimal():
                        data[key[:-3]] = int(val)
                data["process_init"] = data.pop("main_epoch") - epoch
                data["visible"] = visible
                data["launch_to_present"] = data["process_init"] + data["first_present"]
                if "rvui_read" in data:
                    data["load_duration"] = data["rvui_decode"] - data["main"]
                    if "plan_begin" in data:
                        data["plan_duration"] = data["plan_end"] - data["plan_begin"]
                    data["read_duration"] = data["rvui_read"] - data["main"]
                    data["parse_duration"] = data["rvui_parse"] - data["rvui_read"]
                    data["decode_duration"] = data["rvui_decode"] - data["rvui_parse"]
                assert data["process_init"] > 0
                assert data["first_present"] >= data["state_ready"]
                sample = {k: round(v / 1e6, 4) for k, v in data.items()}
                sample["peak_working_set_bytes"] = memory.peak_working_set
                sample["peak_commit_bytes"] = memory.peak_commit
                return sample
            time.sleep(.001)
        raise RuntimeError((exe, p.poll()))
    finally:
        if p.poll() is None:
            p.kill()
            p.wait()


def measure(exes, rounds):
    results = {}
    for path in exes:
        raw = path.read_bytes()
        pe = struct.unpack_from("<I", raw, 60)[0]
        subsystem = struct.unpack_from("<H", raw, pe + 24 + 68)[0]
        sidecar = path.with_suffix(".rvui")
        results[path.stem] = dict(exe=len(raw), subsystem=subsystem, samples=[],
                                  adjacent_rvui=sidecar.stat().st_size if sidecar.exists() else 0)
    with tempfile.TemporaryDirectory() as tmp:
        for i in range(rounds + 1):
            offset = i % len(exes)
            for path in exes[offset:] + exes[:offset]:
                row = results[path.stem]
                sample = run(path, Path(tmp) / f"{path.stem}-{i}")
                if i:
                    row["samples"].append(sample)
                else:
                    row["warmup"] = sample
    for name, row in results.items():
        row["ms"] = {}
        row["bytes"] = {}
        for key in row["samples"][0]:
            values = sorted(s[key] for s in row["samples"])
            unit = "bytes" if key.endswith("_bytes") else "ms"
            row[unit][key] = dict(median=round(statistics.median(values), 4),
                                  p90=values[math.ceil(.9 * rounds) - 1])
        print(name, row["exe"], row["subsystem"], row["ms"]["visible"], row["ms"]["launch_to_present"])
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path, nargs="+")
    parser.add_argument("--rounds", type=int, default=16)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("rounds must be positive")
    args.output.write_text(json.dumps(measure([p.resolve() for p in args.exe], args.rounds), indent=2))
