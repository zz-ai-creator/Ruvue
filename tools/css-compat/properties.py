"""Single-value CSS triage. A clean compile is not proof of paint or behavior."""
import argparse
import csv
import json
import subprocess
import tempfile
from collections import Counter
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
cli = args.cli.resolve(strict=True)
source = Path(__file__).with_suffix(".csv")
with source.open(encoding="utf8", newline="") as f:
    rows = list(csv.DictReader(f))
assert len(set(r["property"] for r in rows)) == len(rows) == 496
tags = {
    "div": "<div/>",
    "text": "<text>Sample words</text>",
    "button": "<button>Sample</button>",
    "textarea": '<textarea aria-label="Text" v-model="state"/>',
    "input": '<input type="checkbox" v-model="state" aria-label="Check"/>',
    "li": "<ul><li>Sample</li></ul>",
    "img": '<img src="demo://mark" alt="Sample"/>',
}


def check(path, tag, declaration):
    ty = "bool" if tag == "input" else "String"
    if declaration.startswith(("flex-direction:", "flex-flow:", "flex-wrap:", "flex-line-count:")):
        declaration = "display:flex;" + declaration
    path.write_text(f'<template><window>{tags[tag]}</window></template>'
                    f'<script lang="rust">type State={ty};</script>'
                    '<style>@keyframes fade {from{opacity:0}to{opacity:1}}'
                    f'{tag}{{{declaration}}}</style>', encoding="utf8")
    result = subprocess.run([cli, "context", path, "--json"], capture_output=True, timeout=60)
    data = json.loads(result.stdout)
    if result.returncode and not data["diagnostics"]:
        raise RuntimeError(result.stderr)
    return ("rejected" if not data["ok"] else "warning" if data["diagnostics"] else "accepted",
            "|".join(sorted({d["code"] for d in data["diagnostics"]})))


with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "App.rv"
    for tag in sorted({r["tag"] for r in rows}):
        if check(path, tag, "")[0] != "accepted":
            raise RuntimeError("Invalid control for " + tag)
    for row in rows:
        row["status"], row["codes"] = check(path, row["tag"], row["property"] + ":" + row["value"])
        if row["value"] in ("initial", "unset"):
            row["status"] = "reset-" + row["status"]
with args.output.open("w", encoding="utf8", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
print(Counter(r["status"] for r in rows))
