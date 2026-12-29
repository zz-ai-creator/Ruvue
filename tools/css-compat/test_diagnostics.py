"""Focused integration checks for the resident CLI and the optional parser cache."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import sys
from unittest.mock import patch

from diagnostics import contexts
import stylo_preflight
from verify import inventory


def compare_cli(cli, folder):
    path = folder / "App.rv"
    samples = [
        ("div", "color:red"),
        ("div", "background-repeat:repeat"),
        ("div", "background-repeat:no-repeat"),
        ("div", "background-repeat:repeat-x"),
        ("div", "background-repeat:initial"),
        ("div", "background-repeat:revert-layer"),
        ("text", "text-decoration-color:red"),
        ("text", "text-decoration-color:invalid"),
        ("div", "will-change:opacity"),
        ("div", "will-change:unknown"),
        ("div", "color:red"),
    ]
    accepted = [True, False, True, False, False, True, True, False, True, False, True]
    with contexts(cli) as stream, contexts(cli, serial=True) as serial:
        for (tag, css), expected in zip(samples, accepted, strict=True):
            path.write_text(f'<template><window><{tag}>Sample</{tag}></window></template>'
                            f'<style>/*中🙂*/{tag}{{{css}}}</style>', encoding="utf8")
            measured = stream(path)
            original = serial(path)
            assert measured["ok"] == original["ok"] == expected, (css, measured)
            assert measured["diagnostics"] == original["diagnostics"], css
    bad = folder / "invalid.rv"
    bad.write_text("<template><window/></template><style>window{color:bad}</style>")
    check = [cli, "check", "--fast", "--json"]
    paths = [path, bad, path]
    requests = "".join(json.dumps(dict(id=i, entry=str(p))) + "\n" for i, p in enumerate(paths))
    result = subprocess.run([*check, "--batch"], input=requests.encode(), capture_output=True,
                            timeout=60, check=True)
    *replies, end = map(json.loads, result.stdout.splitlines())
    assert end == {"schemaVersion": 1, "completed": len(paths)}
    for i, (reply, p) in enumerate(zip(replies, paths, strict=True)):
        original = json.loads(subprocess.run([*check, p], capture_output=True, timeout=60).stdout)
        assert reply == dict(schemaVersion=1, id=i, ok=original["ok"], diagnostics=original["diagnostics"])
    assert [r["ok"] for r in replies] == [True, False, True]
    for data in [b"not json\n", b'{"id":1,"entry":"x"}\n', b'{"id":0,"entry":""}\n',
                 b'{"id":0,"entry":"x","run":true}\n']:
        invalid = subprocess.run([*check, "--batch"], input=data, capture_output=True, timeout=60)
        assert invalid.returncode and not invalid.stdout
    assert subprocess.run([cli, "check", "--json", "--batch"], input=b"",
                          capture_output=True, timeout=60).returncode


def cache_checks(tool, folder):
    cache = folder / "cache"
    report = folder / "report.json"
    sheets = [("first", "p{color:red}"), ("duplicate", "p{color:red}"), ("bad", "p{color:bad}")]

    def run():
        return stylo_preflight.preflight(tool, cache, "test", sheets, report)

    cold = run()
    original = json.loads(report.read_bytes())["results"]
    assert cold["parsed"] == 2 and cold["issues"] == 1 and cold["sheets"] == 3
    with patch.object(stylo_preflight, "batch", side_effect=AssertionError("unexpected process")):
        assert run()["hits"] == 2
    assert original == json.loads(report.read_bytes())["results"]
    sheets[1] = ("changed", "p{color:blue}")
    assert run()["parsed"] == 1
    receipt = cache / "test.json"
    state = json.loads(receipt.read_bytes())
    next(iter(state["items"].values()))["result"]["rules"] = 99
    receipt.write_text(json.dumps(state))
    assert run()["parsed"] == 1
    state = json.loads(receipt.read_bytes())
    state["tool"] = "other-version"
    receipt.write_text(json.dumps(state))
    assert run()["parsed"] == 3
    receipt.write_bytes(b"{")
    with patch.object(stylo_preflight, "batch", return_value=[]):
        try:
            run()
        except ValueError:
            pass
        else:
            raise AssertionError("accepted incomplete preflight")
    assert receipt.read_bytes() == b"{"
    assert run()["parsed"] == 3
    normal = inventory(Path("cli"), Path("browser"), folder, True)
    opted = inventory(Path("cli"), Path("browser"), folder, True, tool, cache)
    for (label, command, registry), (name, args, profile) in zip(normal, opted, strict=True):
        assert (label, registry) == (name, profile)
        extra = ("--stylo", tool, "--stylo-cache", cache) if label in {
            "properties", "imports", "candidate-properties", "candidate-imports"} else ()
        assert args == command + extra


def compare_properties(cli, tool, folder):
    script = Path(__file__).with_name("properties.py")
    outputs = []
    for name in ("serial", "cold", "warm"):
        path = folder / (name + ".csv")
        args = [sys.executable, "-X", "utf8", script, cli, path, "--wide", "--check"]
        if name == "serial":
            args.append("--serial")
        else:
            args.extend(["--stylo", tool, "--stylo-cache", folder / "properties-cache"])
        subprocess.run(args, check=True, timeout=900)
        outputs.append(path.read_bytes())
    assert outputs[0] == outputs[1] == outputs[2]
    cold, warm = (json.loads((folder / (name + ".stylo.json")).read_bytes()) for name in ("cold", "warm"))
    assert cold["results"] == warm["results"]
    assert cold["summary"]["hits"] == warm["summary"]["parsed"] == 0
    assert cold["summary"]["parsed"] == warm["summary"]["hits"] > 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--stylo", type=Path, required=True)
    parser.add_argument("--compare-properties", action="store_true")
    options = parser.parse_args()
    if not __debug__:
        raise SystemExit("Enable Python assertions")
    with tempfile.TemporaryDirectory() as directory:
        compare_cli(options.cli.resolve(strict=True), Path(directory))
        cache_checks(options.stylo.resolve(strict=True), Path(directory))
        if options.compare_properties:
            compare_properties(options.cli.resolve(strict=True), options.stylo.resolve(strict=True),
                               Path(directory))
    print("Diagnostic stream, cache and gate inventory passed.")
