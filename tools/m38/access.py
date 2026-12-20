"""Inspect native accessibility nodes before and after scrolling a fixed list (Windows)."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time

win = runpy.run_path(str(Path(__file__).resolve().parents[1]/"m40/scroll.py"))
u = win["u"]
meta = json.loads(Path(sys.argv[1]).read_bytes())
assert meta["ok"] and meta["requestedRenderer"] == "software"
shell = Path(os.environ["WINDIR"])/"System32/WindowsPowerShell/v1.0/powershell.exe"

def rows(h, pid):
    assert win["locate"](pid) == h
    script = """
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$window=[Windows.Automation.AutomationElement]::FromHandle([IntPtr]HWND_VALUE)
if ($window.Current.ProcessId -ne PID_VALUE) { throw 'Unexpected PID' }
$buttons=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button)
foreach ($item in $window.FindAll([Windows.Automation.TreeScope]::Descendants,$buttons)) {
    if ($item.Current.ProcessId -ne PID_VALUE) { throw 'Unexpected element' }
    $item.Current.Name
}
""".replace("HWND_VALUE",str(h)).replace("PID_VALUE",str(pid))
    output = subprocess.check_output([shell,"-NoProfile","-Command",script],timeout=15,
                                     env=dict(os.environ,PSModulePath=str(shell.parent/"Modules")))
    result = output.decode("ascii").splitlines()
    print(result, flush=True)
    assert 10 <= len(result) <= 11 and len(set(result)) == len(result)
    return result

with subprocess.Popen([meta["executable"]],env=dict(os.environ,RUVUE_EXPERIMENTAL_WINDOW="results",RUVUE_TEST_ROWS="100")) as child:
    try:
        start = time.monotonic()
        while not (h:=win["locate"](child.pid)):
            assert child.poll() is None and time.monotonic()-start<30
            time.sleep(.05)
        time.sleep(.5)
        cursor = win["w"].POINT()
        assert u.GetCursorPos(win["c"].byref(cursor))
        assert u.SetWindowPos(h,-1,cursor.x-90,cursor.y-100,0,0,1|16)
        time.sleep(.4)
        initial = rows(h,child.pid)
        assert initial == [f"Row {i} value 0" for i in range(10)]
        for direction, first in [(-1,9),(-1,18),(1,9),(1,0)]:
            pt = win["w"].POINT(60+first,90)
            assert u.ClientToScreen(h,win["c"].byref(pt))
            assert u.PostMessageW(h,512,0,60+first+(90<<16))
            assert u.PostMessageW(h,522,((direction*120*6)&65535)<<16,(pt.x&65535)+((pt.y&65535)<<16))
            time.sleep(.5)
            visible = rows(h,child.pid)
            assert visible == [f"Row {i} value 0" for i in range(first,first+10)]
            if first>=10:
                assert set(visible).isdisjoint(initial)
            elif first==0:
                assert visible == initial
        assert u.PostMessageW(h,16,0,0)
        assert child.wait(3)==0
    finally:
        if child.poll() is None:
            child.kill()
