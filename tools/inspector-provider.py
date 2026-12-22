"""Windows real-window acceptance for the M38 fixed CounterRow fixture."""
import ctypes as c
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time

if sys.argv[2:] not in ([], ["--counter"], ["--depth"]) or len(sys.argv) < 2:
    raise SystemExit("Usage: inspector-provider.py build.json [--counter|--depth]")
from concurrent.futures import ThreadPoolExecutor

sys.dont_write_bytecode = True
tools = Path(os.environ["RUVIS_PATH"]) / "tools"
sys.path.insert(0, str(tools))
from test_live_inspector import user, wait, window

binary = json.loads(Path(sys.argv[1]).read_bytes())["executable"]
kernel = c.WinDLL("kernel32", use_last_error=True)
create = kernel.CreateNamedPipeW
create.restype = c.c_void_p
nonce = secrets.token_hex(16)
# Inbound, single instance, first-instance-only and no remote clients.
pipe = c.c_void_p(create(r"\\.\pipe\ruvue-inspector-" + nonce, 0x80001, 8, 1, 0, 512, 0, None))
assert pipe.value != c.c_void_p(-1).value
env = dict(os.environ, RUVUE_INSPECTOR_PIPE=nonce, RUVUE_TEST_ROWS="100")
env.pop("RUVIS_INSPECTOR", None)
app = subprocess.Popen([binary], env=env, stdout=subprocess.DEVNULL)
client = None


def connect():
    if not kernel.ConnectNamedPipe(pipe, None) and c.get_last_error() != 535:
        raise c.WinError(c.get_last_error())


def ask(op, **args):
    client.stdin.write(json.dumps(dict(version=1, op=op, **args)).encode()+b"\n")
    client.stdin.flush()
    reply = json.loads(client.stdout.readline())
    if "error" in reply:
        raise RuntimeError(reply["error"])
    return reply["result"]


def check():
    data = ask("providers")
    report = data["providers"]["ruvue"]
    assert data["revision"] == ask("timeline")["providerSerial"]
    nodes = {n["id"] for n in ask("snapshot")["nodes"]}
    seen = set()
    buttons = []
    for row in report["elements"]:
        assert row["id"] not in seen
        assert row["parent"] is None or row["parent"] in seen
        seen.add(row["id"])
        assert set(row["nativeNodes"]) <= nodes
        if row["name"] == "button":
            assert row["computed"]["opacity"] == 1
            buttons.append(row)
    if sys.argv[2:] == ["--counter"]:
        assert report["components"] == []
        assert set(report["capabilities"]) == {"elements", "styles", "computed"}
        assert any(e["name"]=="switch" for e in report["elements"])
        assert "Counter" not in json.dumps(report) and "Increment" not in json.dumps(report)
        print("counter", len(seen),report["capabilities"])
        return data["revision"], []
    assert len(buttons) in [10, 11]
    blob = json.dumps(report)
    assert "Row 0 value" not in blob
    if "--depth" in sys.argv:
        for b in buttons:
            assert b["source"] == dict(file="CounterRow.rv", line=2,column=20)
            assert any(s.get("source")==dict(file="CounterRow.rv",line=12,column=23)
                       and s["property"]=="width" for s in b["styles"])
        assert report["components"][0]["source"]==dict(file="Window.rv",line=2,column=3)
        for comp in report["components"][1:]:
            assert any(d["columns"] and d["fields"]==["field0","field1"] for d in comp["dependencies"])
        assert json.dumps(str(Path.cwd()))[1:-1] not in blob and "increment" not in blob
    else:
        assert "Window.rv" not in blob and "CounterRow.rv" not in blob
    if sys.argv[2:] != ["--counter"]:
        comps = report["components"]
        assert len(comps) == len(buttons) + 1
        assert comps[0]["parent"] is None and comps[0]["dependencies"]
        assert set(report["capabilities"]) == {"elements", "computed", "styles", "components",
                                                "props", "state", "dependencies"}
        for comp in comps[1:]:
            assert comp["parent"] == comps[0]["id"]
            assert list(comp["props"].values()) == ["String"]
            assert list(comp["state"].values()) == ["Int"]
            assert set(comp["nativeNodes"]) <= nodes
        assert {b["component"] for b in buttons} == {x["id"] for x in comps[1:]}
        assert all(b["styles"] for b in buttons)
        assert any(e.get("inherited",{}).get("color",{}).get("from")==e["parent"]
                   for e in report["elements"] if e["parent"])
    print("revision",data["revision"],"elements",len(seen),"buttons",len(buttons),report["capabilities"])
    return data["revision"], buttons


try:
    with ThreadPoolExecutor(1) as pool:
        job = pool.submit(connect)
        try:
            job.result(timeout=20)
        finally:
            if not job.done():
                kernel.CancelIoEx(pipe, None)
    buf = c.create_string_buffer(512)
    n = c.c_uint()
    used = 0
    while not buf.value.endswith(b"\n"):
        assert used < 512 and kernel.ReadFile(pipe,c.byref(buf,used),512-used,c.byref(n),None) and n.value
        used += n.value
    kernel.DisconnectNamedPipe(pipe)
    hwnd = wait(lambda:window(app.pid))
    user.SetForegroundWindow(hwnd)
    time.sleep(.6)
    if inspector := os.getenv("RUVUE_INSPECTOR_CLIENT"):
        native = subprocess.run([inspector, "--dump"], input=buf.value, env=env,
                                capture_output=True, timeout=15)
        assert native.returncode == 0
        dump = json.loads(native.stdout)
        assert "snapshot" in dump and "frames" in dump
        report = dump["providers"]["ruvue"]
        assert buf.value.strip() not in native.stdout and b"Row 0 value" not in native.stdout
        print("native dump", len(report["components"]), len(report["elements"]), len(dump["frames"]))
    client = subprocess.Popen([sys.executable,"-u",str(tools/"inspector.py"),"stream"],
                              stdin=-1,stdout=-1,env=env,stderr=subprocess.DEVNULL)
    client.stdin.write(buf.value)
    client.stdin.flush()
    c.memset(buf,0,512)
    before, buttons = check()
    if inspector:
        assert report == ask("providers")["providers"]["ruvue"]
        print("native and stream reports identical")
    time.sleep(.2)
    assert check()[0]==before
    if "--depth" in sys.argv:
        hit = (c.c_long*2)(80,15)
        assert user.ClientToScreen(hwnd,hit) and user.SetCursorPos(*hit)
        time.sleep(.1)
        for number in range(2):
            def focused():
                if user.GetForegroundWindow()!=hwnd:
                    user.SetForegroundWindow(hwnd)
                return user.GetForegroundWindow()==hwnd
            wait(focused)
            assert user.SetCursorPos(hit[0]-6,hit[1])
            time.sleep(.08)
            assert user.SetCursorPos(*hit)
            time.sleep(.12)
            cursor = (c.c_long*2)()
            assert user.GetCursorPos(cursor) and list(cursor)==list(hit)
            assert user.GetForegroundWindow()==hwnd
            prior=ask("providers")["providers"]["ruvue"]["components"]
            for msg in [0x200,0x201,0x202]:
                assert user.PostMessageW(hwnd,msg,int(msg==0x201),80|(15<<16))
            def changed():
                comps=ask("providers")["providers"]["ruvue"]["components"]
                return any(x.get("updates")!=y.get("updates") and
                           "text" in x["updates"][0]["fields"] for x,y in zip(comps,prior))
                time.sleep(.06)
            wait(changed)
            time.sleep(.2)
            comps=ask("providers")["providers"]["ruvue"]["components"]
            assert [x["id"] for x,y in zip(comps,prior) if x.get("updates")!=y.get("updates")]==[buttons[0]["component"]]
            assert comps[1]["updates"][0]["reason"]=="projection"
            before,_=check()
            print("row projection",comps[1]["updates"])
    point = (c.c_long*2)(80,80)
    assert user.ClientToScreen(hwnd,point)
    for delta in ((-120,120) if buttons else ()):
        assert user.SetCursorPos(point[0]-6,point[1])
        time.sleep(.08)
        assert user.SetCursorPos(*point)
        time.sleep(.1)
        cursor = (c.c_long*2)()
        assert user.GetCursorPos(cursor) and list(cursor)==list(point)
        assert user.PostMessageW(hwnd,0x200,0,80|(80<<16))
        assert user.PostMessageW(hwnd,0x20a,(delta&65535)<<16,(point[0]&65535)|((point[1]&65535)<<16))
        wait(lambda:ask("timeline")["providerSerial"]>before)
        time.sleep(.5)
        revision, current = check()
        assert revision>before
        assert buttons[0]["id"] not in {b["id"] for b in current}
        before = revision
    client.stdin.close()
    assert client.wait(5)==0
    user.PostMessageW(hwnd,16,0,0)
    assert app.wait(8)==0
    print("PASS")
finally:
    kernel.CloseHandle(pipe)
    for child in [client,app]:
        if child and child.poll() is None:
            child.terminate()
            child.wait()
