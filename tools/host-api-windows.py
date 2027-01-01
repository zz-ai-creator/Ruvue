"""Launch each real Windows desktop host and check title and DPI-scaled client size."""
import ctypes as c
from ctypes import wintypes as w
import json
import os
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
    <button @click="activate()">Inspect</button>
  </window>
</template>
"""
rust = """<script lang="rust">
type State = i32;
fn activate(state: &mut State, tasks: &mut Tasks<State>) {
    *state += 1;
    tasks.host().browser_window().unwrap().set_content_size(400,240).unwrap();
    tasks.host().browser_window().unwrap().set_title("Window confirmed".into()).unwrap();
}
</script>
"""


def probe(exe, name="Window probe", expected="Window confirmed", logical=(400, 240), buttons=None, titles=None):
    proc = subprocess.Popen([exe])
    hwnd = None
    try:
        for _ in range(150):
            candidate = user.FindWindowW(None, name)
            pid = w.DWORD()
            if candidate:
                user.GetWindowThreadProcessId(w.HWND(candidate), c.byref(pid))
                if pid.value == proc.pid:
                    hwnd = w.HWND(candidate)
                    break
            time.sleep(.1)
        assert hwnd, "No test window"
        assert user.IsWindow(hwnd)

        def wait_for_title(wanted):
            buf = c.create_unicode_buffer(160)
            for _ in range(100):
                user.GetWindowTextW(hwnd, buf, 160)
                if buf.value == wanted:
                    return
                time.sleep(.05)
            raise AssertionError((wanted, buf.value))

        time.sleep(.6)
        if buttons:
            for button, wanted in zip(buttons, titles or ["Playing", "Paused", expected], strict=True):
                # Invoke named actions in the test process without taking foreground focus.
                command = f"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = [Windows.Automation.AutomationElement]::FromHandle([IntPtr]{hwnd.value})
if ($root.Current.ProcessId -ne {proc.pid}) {{ throw 'Window changed' }}
$condition = [Windows.Automation.PropertyCondition]::new(
    [Windows.Automation.AutomationElement]::NameProperty, '{button}')
$node = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
$node.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
"""
                shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
                subprocess.run([shell, "-NoProfile", "-NonInteractive", "-Command", command],
                               check=True, timeout=15, creationflags=subprocess.CREATE_NO_WINDOW)
                wait_for_title(wanted)
                time.sleep(.35)
        for key in (() if buttons else (9, 13)):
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
            if title.value == expected and size == tuple(round(x*dpi/96) for x in logical):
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
    buttons = ("Play", "Pause", "Inspect")
    for engine in ("native",):

        if "--collections" in sys.argv:
            folder = Path("examples/host-api")
            src = folder / "Collections.rv"
            text = src.read_text(encoding="utf8")
            if engine == "native":
                text = text.replace('d["ns"]["layout"].is_number()', 'd["ns"]["layout"].is_number() && d["ns"]["present"].is_number()')
                for name, title in (("populate","Loaded"),("locate","Located"),("inspect","Inspected"),("report",None)):
                    marker = "fn " + name + "(&mut self, tasks: &mut Tasks<Self>) {"
                    at = text.index("\n    }", text.index(marker))
                    value = "self.status.clone()" if title is None else json.dumps(title)+".into()"
                    text = text[:at]+"\n        h.browser_window().unwrap().set_title("+value+").unwrap();"+text[at:]
            app = Path(directory) / "CollectionProbe.rv"
            app.write_text(text, encoding="utf8")
            result = json.loads(subprocess.check_output([cli, "build", app, "--engine", engine, "--json"]))
            expected = "After 9992 true true 9999 1 88 true"
            print(engine,probe(result["executable"],"Directory",expected,(420,460),
                               ["Load","Locate","Inspect","Report"],["Loaded","Located","Inspected",expected]))
            continue
        if "--studio" not in sys.argv:
            app = Path(directory) / "App.rv"
            app.write_text(template + rust, encoding="utf-8")
            output = subprocess.check_output([cli, "build", app, "--engine", engine, "--json"])
            print(engine, probe(json.loads(output)["executable"]))

            continue
        # Only instrument a temporary copy. Read the actual action results via the window title.
        source = Path(__file__).resolve().parents[1] / "examples/host-api"
        if engine == "native":
            text = (source / "Studio.rv").read_text(encoding="utf-8").replace(
                'e[0]["kind"].as_str().unwrap_or_default());',
                'e[0]["kind"].as_str().unwrap_or("none")); h.browser_window().unwrap().set_title(self.status.clone()).unwrap();')
        # Synchronize each real activation before advancing to the next focus target.
        for action, title in (("start", "Playing"), ("sample", "Paused")):
            if engine == "native":
                marker = "fn " + action + "(&mut self, tasks: &mut Tasks<Self>) {"
                command = 'tasks.host().browser_window().unwrap().set_title("' + title + '".into()).unwrap();'
            assert marker in text, marker
            text = text.replace(marker, marker + "\n    " + command)
        app = Path(directory) / "Studio.rv"
        app.write_text(text, encoding="utf-8")
        output = subprocess.check_output([cli, "build", app, "--engine", engine, "--json"])
        print(engine, probe(json.loads(output)["executable"], "Motion lab",
                            "1/1/12/137/true/20/0.5/none", (400, 420), buttons))
