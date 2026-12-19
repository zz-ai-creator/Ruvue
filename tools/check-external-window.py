"""Windows integration test. Exercise the actual visible Window and Texture examples."""
import argparse
import ctypes
from ctypes import wintypes
import json
from pathlib import Path
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
user = ctypes.WinDLL("user32", use_last_error=True)
callback = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user.EnumWindows.argtypes = (callback, wintypes.LPARAM)
user.GetWindowThreadProcessId.argtypes = (wintypes.HWND, ctypes.POINTER(wintypes.DWORD))
user.IsWindowVisible.argtypes = (wintypes.HWND,)
user.PostMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)


def close_window(child):
    @callback
    def visit(hwnd, _):
        pid = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value == child.pid and user.IsWindowVisible(hwnd) and child.poll() is None:
            user.PostMessageW(hwnd, 0x0010, 0, 0)
        return True

    user.EnumWindows(visit, 0)


def verify(cli, folder, example, engine):
    texture = example == "texture"
    options = ["--renderer", "gles", "--texture-d3d11"] if texture else []
    stem = folder / f"{example}-{engine}"
    build = subprocess.run([cli, "build", f"examples/{example}/App.rv", "--engine", engine,
                            *options, "--json"], cwd=ROOT, capture_output=True, timeout=600)
    stem.with_suffix(".json").write_bytes(build.stdout)
    build.check_returncode()
    info = json.loads(build.stdout)
    assert info["engine"] == engine and info["ok"]
    ready = rb"Texture generation \d+ device \d+ Copied" if texture else rb"Attached at \[.+\]"
    log = stem.with_suffix(".log")
    with log.open("xb") as err, subprocess.Popen([info["executable"]], stderr=err) as child:
        try:
            deadline = time.monotonic() + 15
            while not re.search(ready, log.read_bytes()):
                if child.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError((stem, log.read_bytes()[-500:]))
                time.sleep(.05)
            close_window(child)
            assert child.wait(timeout=5) == 0
        finally:
            if child.poll() is None:
                child.kill()
    data = log.read_bytes()
    if not texture:
        assert data.count(b"Detached") == 1 and data.index(b"Attached") < data.index(b"Detached")
    assert b"Texture:" not in data and b"presentation failed" not in data
    print(stem.name, data[:150])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    for mode in ("surface", "texture"):
        for vm in ("quickjs", "v8"):
            verify(args.cli.resolve(), args.output, mode, vm)
