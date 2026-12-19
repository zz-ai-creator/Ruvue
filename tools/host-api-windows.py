"""Launch each real Windows desktop host and check title and DPI-scaled client size."""
import ctypes as c
from ctypes import wintypes as w
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

user = c.windll.user32
user.SetProcessDPIAware()
user.FindWindowW.restype = w.HWND
cli = Path(sys.argv[1]).resolve()
template = """<template>
  <window title="Window probe" width="320px" height="180px">
    <button @click="activate">Inspect</button>
  </window>
</template>
"""
rust = """<script lang="rust">
type State = i32;
fn activate(state: &mut State, tasks: &mut Tasks<State>) {
    *state += 1;
    tasks.host().window(app::Window::Resize([400, 240]));
    tasks.host().window(app::Window::Title("Window confirmed".into()));
}
</script>
"""
ts = """<script setup lang="ts">
import { currentWindow } from "ruvue/host"
function activate() {
  currentWindow({ resize: [400, 240] })
  currentWindow({ title: "Window confirmed" })
}
</script>
"""


def probe(exe):
    proc = subprocess.Popen([exe])
    hwnd = None
    try:
        for _ in range(150):
            candidate = user.FindWindowW(None, "Window probe")
            pid = w.DWORD()
            if candidate:
                user.GetWindowThreadProcessId(w.HWND(candidate), c.byref(pid))
                if pid.value == proc.pid:
                    hwnd = w.HWND(candidate)
                    break
            time.sleep(.1)
        assert hwnd, "No test window"
        time.sleep(.6)
        for key in (9, 13):  # Tab, Enter. Only address our own window.
            scan = user.MapVirtualKeyW(key, 0)
            for msg in (256, 257):
                flags = 1 | (scan << 16) | (0xc0000000 if msg == 257 else 0)
                assert user.PostMessageW(hwnd, msg, key, flags)
                time.sleep(.2)
        for _ in range(50):
            title = c.create_unicode_buffer(100)
            user.GetWindowTextW(hwnd, title, 100)
            rect = w.RECT()
            assert user.GetClientRect(hwnd, c.byref(rect))
            dpi = user.GetDpiForWindow(hwnd)
            size = (rect.right, rect.bottom)
            if title.value == "Window confirmed" and size == tuple(round(x*dpi/96) for x in (400, 240)):
                return title.value, size, dpi
            time.sleep(.1)
        raise AssertionError((title.value, size, dpi))
    finally:
        if proc.poll() is None:
            if hwnd:
                user.PostMessageW(hwnd, 16, 0, 0)
            try:
                proc.wait(3)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait()


with tempfile.TemporaryDirectory() as directory:
    for engine in ("native", "quickjs", "v8"):
        app = Path(directory) / "App.rv"
        app.write_text(template + (rust if engine == "native" else ts), encoding="utf-8")
        output = subprocess.check_output([cli, "build", app, "--engine", engine, "--json"])
        print(engine, probe(json.loads(output)["executable"]))
