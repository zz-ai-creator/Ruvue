"""Windows-only generated-host wheel replay. Pass software and GPU build JSON paths."""
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import time

u = c.WinDLL("user32",use_last_error=True)
u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
u.GetWindowThreadProcessId.argtypes = (w.HWND,c.POINTER(w.DWORD))
u.PostMessageW.argtypes = (w.HWND,w.UINT,w.WPARAM,w.LPARAM)
u.ClientToScreen.argtypes = (w.HWND,c.POINTER(w.POINT))
u.GetDpiForWindow.argtypes = (w.HWND,)
u.SetWindowPos.argtypes = (w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT)

def locate(pid):
    handles = []
    @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
    def visit(hwnd,_):
        owner = w.DWORD()
        u.GetWindowThreadProcessId(hwnd,c.byref(owner))
        if owner.value == pid and u.IsWindowVisible(hwnd):
            rect = w.RECT()
            if u.GetClientRect(hwnd,c.byref(rect)) and rect.right >= 320 and rect.bottom >= 240:
                handles.append(hwnd)
        return True
    u.EnumWindows(visit,0)
    return handles[0] if len(handles)==1 else None

def frames(path):
    return [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()
            if line.startswith('{"cache"') and line.endswith("}")]

def replay(meta,mode):
    renderer=meta["requestedRenderer"]
    path=Path("target")/f"m40-{renderer}-{mode}.log"
    env=dict(os.environ,RUVUE_EXPERIMENTAL_WINDOW=mode,RUVUE_FRAME_TRACE="1",RUVUE_TEST_ROWS="100")
    with path.open("wb") as out, subprocess.Popen([meta["executable"]],env=env,stderr=out) as p:
        try:
            start=time.monotonic()
            while not frames(path) or not (h:=locate(p.pid)):
                if p.poll() is not None or time.monotonic()-start>90:
                    raise RuntimeError(f"No first presentation {path}")
                time.sleep(.05)
            # Keep the real cursor inside this probe without moving the user's pointer.
            cursor=w.POINT()
            assert u.GetCursorPos(c.byref(cursor))
            if not u.SetWindowPos(h,-1,cursor.x-90,cursor.y-100,0,0,1|16): raise c.WinError(c.get_last_error())
            time.sleep(.4)
            dpi=u.GetDpiForWindow(h)
            for i,dy in enumerate([-120]*6+[120]*6):
                assert locate(p.pid)==h
                x=60+i%5
                point=w.POINT(x,90)
                assert u.ClientToScreen(h,c.byref(point))
                assert u.PostMessageW(h,512,0,x+(90<<16))
                assert u.PostMessageW(h,522,(dy&65535)<<16,(point.x&65535)+((point.y&65535)<<16))
                start=time.monotonic()
                while sum(bool(f["scrolls"]) for f in frames(path))<=i:
                    if time.monotonic()-start>3:
                        raise RuntimeError(f"Missing scroll frame {i} in {path}")
                    time.sleep(.01)
                time.sleep(.1)
            assert u.PostMessageW(h,16,0,0)
            assert p.wait(3)==0
        finally:
            if p.poll() is None:
                p.kill()
                p.wait()
    data=frames(path)
    moving=[f for f in data if f["scrolls"]]
    assert len(moving)>=12 and all(f["lost"]==0 for f in data)
    assert all(f["worker"]["native"]["vmCalls"]==0 for f in data)
    assert renderer in ("software", "gpu")
    if renderer=="gpu":
        assert all(isinstance(f["gpu"]["renderer"], str) and f["gpu"]["renderer"].strip()
                   and not f["gpu"]["fallback"] and not f["gpu"]["readbackBytes"] for f in data)
    else:
        assert all(f["gpu"] is None for f in data)
    print(renderer,mode or "all",dpi,len(moving),sorted(set(f["mounted"] for f in data)),
          {k:median(f["ns"][k] for f in moving) for k in ["layout","paint","present"]},flush=True)

if __name__ == "__main__":
    for filename in sys.argv[1:]:
        meta=json.loads(Path(filename).read_bytes())
        assert meta["ok"] and not meta["requiresVm"]
        for mode in ("","results"):
            replay(meta,mode)
