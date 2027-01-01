import json, pathlib, subprocess, tempfile
root = pathlib.Path(__file__).resolve().parents[2]
cli = root / "target/debug/ruvue.exe"
with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    app = pathlib.Path(tmp) / "App.rv"
    for body in ["<window/>","<main/>","<div/>","<button>Go</button>","<div/><div/>","Hello",""]:
        app.write_text(f"<template>{body}</template>", encoding="utf8")
        p = subprocess.run([cli, "context", app, "--json"], capture_output=True)
        result = json.loads(p.stdout)
        print(repr(body), result["ok"], [d["message"] for d in result["diagnostics"]][:1])
        assert result["ok"] == (body == "<window/>"), body
