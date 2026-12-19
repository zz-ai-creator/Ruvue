"""Run with a freshly built Ruvue executable. See README.md."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from audit_warnings import report

root = Path(__file__).resolve().parent
cli = Path(sys.argv[1]).resolve(strict=True)
out = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else root / "results"
template = (root / "App.rv").read_bytes()
samples = json.loads((root / "samples.json").read_bytes())


def run(name, css, app):
    directory = out / name
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "App.rv").write_bytes(app)
    sheet = directory / "library.css"
    sheet.write_bytes(css)
    row = {"case": name}
    for action in ("check", "emit"):
        args = [cli, action, "App.rv"]
        if action == "check":
            args.append("--json")
        r = subprocess.run(args, cwd=directory, capture_output=True, timeout=60,
                           env={**os.environ, "RUVUE_CSS_TRACE": "1"})
        (directory / (action + ".log")).write_bytes(r.stderr)
        (directory / (action + ".out")).write_bytes(r.stdout)
        row[action] = r.returncode
        if action == "check" and not r.returncode:
            assert json.loads(r.stdout)["ok"]
        assert sheet.read_bytes() == css
    row["warnings"] = r.stderr.count(b"warning:")
    return row, r.stdout


# Each token must be new relative to the identical template with an empty sheet.
effects = [
    b"ui::Ink::Rgb(30951)", b"ui::TextAlign::Center", b"s.flex_grow = 1.0;",
    b"ui::Ink::Rgb(880381)", b"ui::Ink::Rgb(16777215)",
    b"s.flex_direction = FlexDirection::Column;",
]
rows = []
for index, sample in enumerate(samples, 1):
    css = (root / sample["file"]).read_bytes()
    if hashlib.sha256(css).hexdigest() != sample["sha256"]:
        raise ValueError("Changed CSS input " + sample["file"])
    for cls in [""] + ([sample["matched"]] if "matched" in sample else []):
        name = str(index) + ("-matched" if cls else "")
        app = template.replace(b"container card", b"container card " + cls.encode()) if cls else template
        row, rust = run(name, css, app)
        row["file"] = sample["file"]
        if index <= 11 or cls:
            empty, baseline = run(name + "-empty", b"", app)
            assert not empty["check"] and not empty["emit"]
            row["emit_differs"] = rust != baseline
            if index <= 11:
                token = effects[(index - 1) % 6]
                expected = [token]
                if index in (5, 11):
                    expected.extend([b"Rgb(1400316)", b"s.padding.left = length(16.0)",
                                     b"s.padding.top = length(8.0)", b"line_height:Some(20.0)"])
                if index == 6:
                    expected.extend([b"Rgb(4336341)", b"Rgb(3876289)", b"length(40.0)"])
                row["expected"] = [item.decode() for item in expected]
                row["effect"] = all(item in rust and item not in baseline for item in expected)
            print(row)
        rows.append(row)

control, code = run("recovery", b"""
@unsupported { .sample { background: red } }
@layer test { :host, .sample { background: #2255ee; broken; padding: 8px;
    background: not-a-color; } }
""", template)
assert control["warnings"] and code.count(b"Rgb(2250222)") >= 2
assert not control["check"] and not control["emit"]
(out / "summary.json").write_text(json.dumps(rows, indent=2), encoding="utf8")
failed = [r["case"] for r in rows if r["check"] or r["emit"] or not r.get("effect", True)]
print(len(rows), "cases, failed", failed)
if not failed:
    groups = report(out)
    print(len(set().union(*groups.values())), "warning cases")
sys.exit(bool(failed))
