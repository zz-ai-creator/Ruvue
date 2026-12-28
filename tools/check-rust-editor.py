"""Drive a real rust-analyzer over stdio. No editor plugin or network required."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time


def read(stream, incoming):
    while True:
        header = stream.readline()
        if not header:
            incoming.put(None)
            return
        length = int(header.split(b":")[1])
        while stream.readline() not in (b"\r\n", b"\n", b""):
            pass
        incoming.put(json.loads(stream.read(length)))


def mapped(span, origin):
    def point(pos):
        return dict(line=pos["line"]+origin["line"],
                    character=pos["character"]+(origin["character"] if pos["line"] == 0 else 0))
    return {key: point(span[key]) for key in ("start", "end")}


def analyze(root, file, text, content, origin):
    proc = subprocess.Popen(["rust-analyzer"], cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            env=dict(os.environ, CARGO_NET_OFFLINE="true", RAYON_NUM_THREADS="2"))
    incoming = queue.Queue()
    threading.Thread(target=read, args=(proc.stdout, incoming), daemon=True).start()
    seq = 0
    ready = False

    def send(**payload):
        body = json.dumps(dict(jsonrpc="2.0", **payload)).encode()
        proc.stdin.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
        proc.stdin.flush()

    def request(method, params):
        nonlocal seq, ready
        seq += 1
        send(id=seq, method=method, params=params)
        end = time.monotonic() + 60
        while True:
            msg = incoming.get(timeout=max(0, end-time.monotonic()))
            assert msg is not None, "language server exited"
            if "method" in msg:
                if msg["method"] == "experimental/serverStatus":
                    ready = msg["params"]["quiescent"]
                if "id" in msg:
                    send(id=msg["id"], result=None)
                continue
            if msg.get("id") == seq:
                if msg.get("error", {}).get("code") in (-32801, -32802):
                    return None
                assert "error" not in msg, msg.get("error")
                return msg["result"]

    try:
        uri = file.as_uri()
        doc = {"uri": uri}
        init = request("initialize", dict(processId=os.getpid(), rootUri=root.as_uri(),
                                         capabilities={"experimental": {"serverStatusNotification": True}}, initializationOptions={
                                             "checkOnSave": False, "procMacro": {"enable": False},
                                             "cargo": {"buildScripts": {"enable": False}}}))
        send(method="initialized", params={})
        send(method="textDocument/didOpen", params={"textDocument": dict(doc, languageId="rust",
                                                                         text=text, version=1)})
        before = text[:text.index("self.count")+len("self.co")]
        position = dict(line=before.count("\n"), character=len(before.split("\n")[-1].encode("utf-16-le"))//2)
        params = dict(textDocument=doc, position=position)
        for _ in range(300):
            items = request("textDocument/completion", params)
            if isinstance(items, dict):
                items = items["items"]
            if ready and any(x["label"] == "count" for x in items or []):
                break
            time.sleep(.1)
        else:
            raise AssertionError("missing count completion")
        location = request("textDocument/definition", params)
        if isinstance(location, list):
            location = location[0]
        assert location["uri"].lower() == uri.lower()
        assert extract(text, location["range"]) == "count"
        assert extract(content, mapped(location["range"], origin)) == "count"
        renamed = request("textDocument/rename", dict(params, newName="total"))
        changes = renamed.get("changes") or {d["textDocument"]["uri"]: d["edits"]
                                             for d in renamed["documentChanges"]}
        assert len(changes) == 1 and next(iter(changes)).lower() == uri.lower()
        edits = next(iter(changes.values()))
        assert len(edits) == 3
        for edit in sorted(edits, key=lambda e: offset(text, e["range"]["start"]), reverse=True):
            assert extract(text, edit["range"]) == "count"
            assert edit["newText"] == "total"
            text = replace(text, edit["range"], edit["newText"])
            target = mapped(edit["range"], origin)
            assert extract(content, target) == "count"
            content = replace(content, target, edit["newText"])
        # Exercise the same open buffer before either projection reaches disk.
        send(method="textDocument/didChange", params={
            "textDocument": dict(doc, version=2), "contentChanges": [{"text": text}]})
        before = text[:text.index("self.total") + len("self.to")]
        position = dict(line=before.count("\n"),
                        character=len(before.split("\n")[-1].encode("utf-16-le")) // 2)
        params = dict(textDocument=doc, position=position)
        items = request("textDocument/completion", params)
        if isinstance(items, dict):
            items = items["items"]
        labels = {x["label"] for x in items or []}
        assert "total" in labels and "count" not in labels
        location = request("textDocument/definition", params)
        if isinstance(location, list):
            location = location[0]
        assert location["uri"].lower() == uri.lower()
        assert extract(text, location["range"]) == "total"
        assert extract(content, mapped(location["range"], origin)) == "total"
        # Change a sibling module without sending an LSP file-change notification.
        probe = text + "\r\nmod disk;\r\nfn probe() { disk::value(); }"
        send(method="textDocument/didChange", params={
            "textDocument": dict(doc, version=3), "contentChanges": [{"text": probe}]})
        params = dict(textDocument=doc, position=dict(line=probe.count("\n"),
                                                     character=len("fn probe() { disk::va")))
        sibling = file.with_name("disk.rs")
        for line in (0, 2):
            if line:
                sibling.write_text("\n\npub fn value() {}\n", encoding="utf-8")
            for _ in range(100):
                loc = request("textDocument/definition", params)
                if isinstance(loc, list) and loc:
                    loc = loc[0]
                if (loc and loc["uri"].lower() == sibling.as_uri().lower()
                        and loc["range"]["start"]["line"] == line):
                    break
                time.sleep(.1)
            else:
                raise AssertionError(("sibling definition not refreshed", line, loc))
        request("shutdown", None)
        send(method="exit", params=None)
        assert proc.wait(timeout=10) == 0
        print(init.get("serverInfo"), "completion, definition, three rename spans, live rename and disk refresh")
        return text, content
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


def offset(text, pos):
    lines = text.split("\n")
    prefix = lines[pos["line"]].encode("utf-16-le")[:2*pos["character"]].decode("utf-16-le")
    return sum(len(x)+1 for x in lines[:pos["line"]]) + len(prefix)


def extract(text, span):
    return text[offset(text, span["start"]):offset(text, span["end"])]


def replace(text, span, body):
    return text[:offset(text, span["start"])] + body + text[offset(text, span["end"]):]


def exercise(cli, root, inline):
    source = root / "src"
    source.mkdir(parents=True)
    (root / "Cargo.toml").write_text('[workspace]\n[package]\nname="projection"\nversion="0.1.0"\nedition="2024"\n')
    component = source / "App.rv"
    module = source / "lib.rs"
    (source / "disk.rs").write_text("pub fn value() {}\n", encoding="utf-8")
    rust = ('#[derive(Default)] struct State{count:i32}\r\n'
            'impl State{fn step(&mut self){/* 🖌 */self.count+=1;}\r\n'
            'fn display(&self)->i32{self.count}}\r\n')
    prefix = '<template><window><button @click="step()">你好 {{ display }}</button></window></template>'
    suffix = '<style scoped>button { width:120px; }</style>'
    script = f'<script lang="rust">{rust}</script>' if inline else '<script lang="rust" src="./lib.rs"></script>'
    original = prefix + script + suffix
    component.write_bytes(original.encode())
    if not inline:
        module.write_bytes(rust.encode())

    def editor(buffer=None, fmt=False):
        args = [cli, "editor", component, "--json"]
        if fmt:
            args.append("--format")
        if buffer is not None:
            args.append("--stdin")
        return json.loads(subprocess.check_output(args, input=buffer.encode() if buffer is not None else None))

    data = editor()
    assert data["inline"] == inline and data["text"] == rust
    content = original if inline else rust
    assert data["sourceHash"] == hashlib.sha256(content.encode()).hexdigest()
    assert extract(content, data["range"]) == rust
    assert content.encode()[data["byte"]:data["endByte"]] == rust.encode()
    if inline:
        assert "self." in editor(original.replace("self.count+=1;", "self."))["text"]
        module.write_bytes(rust.encode())
    changed, updated = analyze(root, module, data["text"], content, data["range"]["start"])
    assert changed == rust.replace("count", "total")
    assert updated == replace(content, data["range"], changed)
    if not inline:
        module.write_bytes(updated.encode())
    edit = editor(updated if inline else None, True)["edit"]
    formatted = replace(updated, edit["range"], edit["newText"])
    assert "self.total += 1;" in formatted and "\n" not in formatted.replace("\r\n", "")
    if inline:
        assert formatted.startswith(prefix+'<script lang="rust">') and formatted.endswith("</script>"+suffix)
    assert component.read_bytes() == original.encode()
    (component if inline else module).write_bytes(formatted.encode())
    assert editor(fmt=True)["edit"]["newText"] == edit["newText"]
    if not inline:
        subprocess.run(["cargo", "clippy", "--offline", "--lib", "--", "-A", "dead_code", "-D", "warnings"],
                       cwd=root, check=True)
    result = json.loads(subprocess.check_output([cli, "check", component, "--json"]))
    assert result["nativeChecked"]
    print("inline" if inline else "external", "formatted, idempotent, cargo checked")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        for mode in ("inline", "external"):
            exercise(args.cli.resolve(), Path(temp).resolve() / mode, mode == "inline")
