"""Windows shutdown probe. Interact only with the process launched here."""
import ctypes
from ctypes import wintypes as w
import subprocess
import sys
import time

user = ctypes.WinDLL("user32", use_last_error=True)
user.FindWindowExW.argtypes = (w.HWND, w.HWND, w.LPCWSTR, w.LPCWSTR)
user.FindWindowExW.restype = w.HWND
user.GetWindowThreadProcessId.argtypes = (w.HWND, ctypes.POINTER(w.DWORD))
user.PostMessageW.argtypes = (w.HWND, w.UINT, w.WPARAM, w.LPARAM)
user.IsWindow.argtypes = (w.HWND,)

def find(pid):
    h = None
    while True:
        h = user.FindWindowExW(None, h, None, "Frame probe")
        if not h:
            return None
        owner = w.DWORD()
        user.GetWindowThreadProcessId(h, ctypes.byref(owner))
        if owner.value == pid:
            return h

failures = 0
for n in range(int(sys.argv[2])):
    with subprocess.Popen([sys.argv[1]], creationflags=subprocess.CREATE_NO_WINDOW) as child:
        try:
            start = time.monotonic()
            while not (hwnd := find(child.pid)):
                if child.poll() is not None or time.monotonic() - start > 10:
                    raise RuntimeError("No matching test window")
                time.sleep(.02)
            time.sleep(.4 + .1 * (n % 3))
            assert find(child.pid) == hwnd
            start = time.monotonic()
            assert user.PostMessageW(hwnd, 0x10, 0, 0)
            try:
                result = child.wait(timeout=3)
                print(n, result, round((time.monotonic()-start)*1000, 2))
                failures += int(result != 0)
            except subprocess.TimeoutExpired:
                print(n, "timeout", "hwnd_alive", bool(user.IsWindow(hwnd)))
                failures += 1
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
sys.exit(int(failures > 0))
