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
parser.add_argument("--candidate", action="store_true")
parser.add_argument("--check", action="store_true")
parser.add_argument("--wide", action="store_true",
                    help="also probe CSS-wide keywords on cleanly accepted properties")
args = parser.parse_args()
cli = args.cli.resolve(strict=True)
source = Path(__file__).with_suffix(".csv")
with source.open(encoding="utf8", newline="") as f:
    rows = list(csv.DictReader(f))
if len({r["property"] for r in rows}) != 496 or len(rows) != 496:
    raise ValueError("Expected 496 distinct property names")
if args.output.resolve() == source.resolve():
    raise ValueError("Keep measured results separate from the input probes")
# Use the exact compiler under test. Verify the checked-in fixture as an
# independent input before testing the implementation against its contract.
contract = json.loads(subprocess.check_output([cli, "capabilities", "--json"]))["cssContract"]
records = {r["property"]: r for r in contract["probes"]}
if len(records) != len(rows) or len(records) != len(contract["probes"]):
    raise ValueError("CSS contract identity changed")
for row in rows:
    record = records[row["property"]]
    if (row["tag"], row["value"], row["expected"], row["diagnostic"]) != (
            record["tag"], record["value"], record["outcome"], record.get("diagnostic", "")):
        raise ValueError("Stale probe for " + row["property"])
    if args.candidate and "renderer" in record:
        profile = record["renderer"]
        row["expected"] = profile["outcome"]
        row["diagnostic"] = ""
        record["wideAccepted"] = profile["wideAccepted"]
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
        if args.wide and row["status"] == "accepted":
            for keyword in ("initial", "inherit", "unset", "revert", "revert-layer"):
                row[keyword], _ = check(path, row["tag"], row["property"] + ":" + keyword)
with args.output.open("w", encoding="utf8", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=list(dict.fromkeys(key for row in rows for key in row)), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
print(Counter(r["status"] for r in rows))
if args.check:
    differences = [r["property"] for r in rows
                   if (r["expected"], r["diagnostic"]) != (r["status"], r["codes"])]
    if args.wide:
        for row in rows:
            if row["status"] != "accepted":
                continue
            expected = records[row["property"]]["wideAccepted"]
            for word in ("initial", "inherit", "unset", "revert", "revert-layer"):
                if row[word] != ("accepted" if word in expected else "rejected"):
                    differences.append(row["property"] + ":" + word)
    if differences:
        raise SystemExit("Review changed outcomes for " + ", ".join(differences))
