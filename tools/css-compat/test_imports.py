"""Compare one full check with emission against the original two CLI runs."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

from audit_warnings import shared_trace
from import_actions import compile_case
from import_batch import import_batch, read_frame


def invalid_frames(folder):
    source = folder / "cached.rs"
    source.write_bytes(b"stale\n")
    digest = hashlib.sha256(b"ok\n").hexdigest()
    success = dict(schemaVersion=1, ok=True, checkMode="full")
    header = dict(schemaVersion=1, id=0, check=success, rustBytes=3, rustSha256=digest)
    for update, data, sources in [
            (dict(id=1), b"ok\n", {}),
            (dict(rustBytes=-1), b"", {}),
            (dict(rustBytes=True), b"", {}),
            (dict(rustBytes=0), b"", {}),
            (dict(rustBytes=0), b"", {digest: source}),
            (dict(check=dict(schemaVersion=1, ok=False)), b"ok\n", {}),
            ({}, b"ok", {}),
            ({}, b"no\n", {})]:
        stream = io.BytesIO(json.dumps(header | update).encode() + b"\n" + data)
        try:
            read_frame(stream, 0, sources)
        except ValueError:
            continue
        raise AssertionError("Accepted invalid source frame")

    for data, status in [(b"", 0), (b'{"schemaVersion":1,"completed":1}\n', 0),
                         (b'{"schemaVersion":1,"completed":0}\nextra', 0),
                         (b'{"schemaVersion":1,"completed":0}\n', 1)]:
        with patch("import_batch.subprocess.Popen") as popen:
            worker = popen.return_value.__enter__.return_value
            worker.stdout = io.BytesIO(data)
            worker.wait.return_value = status
            try:
                with import_batch("unused"):
                    pass
            except (ValueError, RuntimeError):
                continue
            raise AssertionError("Accepted incomplete batch")


def check_frames(cli, folder):
    # Two identical inputs must still have independent diagnostics and checks.
    app = folder / "App.rv"
    broken = folder / "broken.rv"
    broken.write_text("<template><window/></template><style>window{color:bad}</style>")
    paths = [app, broken, app]
    requests = "".join(json.dumps(dict(id=i, entry=str(p))) + "\n" for i, p in enumerate(paths))
    cmd = [cli, "check", "--emit-rust", "--batch", "--json"]
    result = subprocess.run(cmd, input=requests.encode(), capture_output=True, timeout=60)
    assert result.returncode == 0, result.stdout[:400]
    data = io.BytesIO(result.stdout)
    for i, path in enumerate(paths):
        header = json.loads(data.readline())
        check = subprocess.run([cli, "check", path, "--json"], capture_output=True, timeout=60)
        assert header["schemaVersion"] == 1 and header["id"] == i
        assert header["check"] == json.loads(check.stdout)
        body = data.read(header["rustBytes"])
        if i == 1:
            assert check.returncode and not body and header.get("rustSha256") is None
            continue
        rust = subprocess.check_output([cli, "emit", path], timeout=60, stderr=subprocess.PIPE)
        assert header["rustSha256"] == hashlib.sha256(rust).hexdigest()
        assert body == (rust if i == 0 else b"")
    assert json.loads(data.readline()) == dict(schemaVersion=1, completed=3)
    assert not data.read()
    for bad in [b"not-json", b'{"id":1,"entry":"App.rv"}', b'{"id":0,"entry":"","x":1}']:
        invalid = subprocess.run(cmd, input=bad, capture_output=True, timeout=60)
        assert invalid.returncode and not invalid.stdout


def compare(cli, folder):
    def invoke(*args):
        return subprocess.run([cli, *args], cwd=folder, capture_output=True, timeout=60,
                              env={**os.environ, "RUVUE_CSS_TRACE": "1"})

    app = folder / "App.rv"
    sheet = folder / "library.css"
    app.write_text('<template><window><text class="label">测试</text></window></template>'
                   '<style src="./library.css"></style>', encoding="utf8")
    cases = [".label { color: red }", "/*测试*/.label { broken; color:blue; bad-value:3px }",
             ".label { color: green }"]
    invalid_frames(folder)
    sheet.write_text(cases[1], encoding="utf8")
    check_frames(cli, folder)
    codes = []
    for i, css in enumerate(cases):
        sheet.write_text(css, encoding="utf8")
        check = invoke("check", "App.rv", "--json")
        emit = invoke("emit", "App.rv")
        both = invoke("check", "App.rv", "--emit-rust", "--json")
        assert not (check.returncode or emit.returncode or both.returncode), both.stdout[:450]
        report = json.loads(both.stdout)
        rust = report.pop("rust")
        assert report == json.loads(check.stdout) and report["ok"] and report["checkMode"] == "full"
        assert bool(report["diagnostics"]) == (i == 1)
        assert both.stderr == check.stderr == emit.stderr
        assert (rust if rust.endswith("\n") else rust + "\n").encode() == emit.stdout
        codes.append(rust)
    assert len(set(codes)) == 3
    with import_batch(cli) as worker:
        for seq, i in enumerate([1, 0, 1, 2]):
            directory = folder / f"测试-{seq}"
            directory.mkdir()
            (directory / "App.rv").write_bytes(app.read_bytes())
            css = cases[i].encode()
            (directory / "library.css").write_bytes(css)
            expected = compile_case(cli, directory, css)
            files = {f: (directory / f).read_bytes() for f in ("check.out", "emit.out", "compile.log")}
            assert compile_case(cli, directory, css, worker=worker) == expected
            assert all((directory / f).read_bytes() == data for f, data in files.items())
    # Reuse the same directory across modes and compare the on-disk evidence.
    sheet.write_text(cases[1], encoding="utf8")
    source = sheet.read_bytes()
    baseline = compile_case(cli, folder, source, serial=True)
    expected = {f: (folder / f).read_bytes() for f in ("check.out", "emit.out", "emit.log", "check.log")}
    assert compile_case(cli, folder, source) == baseline
    assert shared_trace(folder) == expected["emit.log"] == expected["check.log"]
    assert all((folder / f).read_bytes() == expected[f] for f in ("emit.out", "check.out"))
    assert not (folder / "emit.log").exists() and not (folder / "check.log").exists()
    (folder / "compile.log").write_bytes(b"")
    try:
        shared_trace(folder)
    except ValueError:
        pass
    else:
        raise AssertionError("Missing warning evidence was accepted")
    assert compile_case(cli, folder, source, serial=True) == baseline
    assert not (folder / "compile.log").exists()
    for flags in [[], ["--json", "--fast"], ["--json", "--ui"], ["--json", "--mount"],
                  ["--json", "--workspace"], ["--json", "--strict"], ["--json", "--batch", "App.rv"]]:
        invalid = invoke("check", "--emit-rust", *flags)
        assert invalid.returncode and b'"rust":' not in invalid.stdout
    app.write_text("<template><window><div/></window></template><style>div{color:invalid}</style>")
    failed = invoke("check", "App.rv", "--emit-rust", "--json")
    ordinary = invoke("check", "App.rv", "--json")
    assert failed.returncode == ordinary.returncode == 1
    assert json.loads(failed.stdout) == json.loads(ordinary.stdout)
    assert "rust" not in json.loads(failed.stdout)
    with import_batch(cli) as batch:
        for worker in [None, batch]:
            (folder / "emit.out").write_bytes(b"stale")
            try:
                compile_case(cli, folder, source, worker=worker)
            except RuntimeError:
                assert not (folder / "emit.out").exists()
                assert json.loads((folder / "check.out").read_bytes()) == json.loads(ordinary.stdout)
            else:
                raise AssertionError("Failed compilation left generated code")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        compare(args.cli.resolve(strict=True), Path(tmp))
    print("Full check and Rust emission matched.")
