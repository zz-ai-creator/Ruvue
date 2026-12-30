"""Run with a freshly built Ruvue executable. See README.md."""
import argparse
from contextlib import nullcontext
import hashlib
import json
from pathlib import Path
import sys

from audit_warnings import report
from import_actions import compile_case
from import_batch import import_batch
import stylo_preflight

root = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("output", type=Path, nargs="?", default=root / "results")
mode = parser.add_mutually_exclusive_group()
mode.add_argument("--single", action="store_true", help="launch one full check with JSON source per case")
mode.add_argument("--serial", action="store_true", help="compare independent check and emit commands")
stylo_preflight.options(parser)
options = parser.parse_args()
cli = options.cli.resolve(strict=True)
out = options.output.resolve()
template = (root / "App.rv").read_bytes()
samples = json.loads((root / "samples.json").read_bytes())


def run(worker, name, source, app):
    directory = out / name
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "App.rv").write_bytes(app)
    sheet = directory / "library.css"
    if isinstance(source, bytes):
        sheet.write_bytes(source)
        expected = source
    else:
        sheet.write_bytes(verified_sheet(source))
        expected = (root / source["file"], source["sha256"])
    return compile_case(cli, directory, expected, serial=options.serial, worker=worker)


# Each token must be new relative to the identical template with an empty sheet.
effects = [
    b"ui::Ink::Rgb(30951)", b"line_height:Some(24.0),align:ui::TextAlign::Center", b"s.flex_grow = 1.0;",
    b"ui::Ink::Rgb(880381)", b"ui::Ink::Rgb(16777215)",
    b"s.flex_direction = FlexDirection::Column;",
]
def verified_sheet(sample):
    css = (root / sample["file"]).read_bytes()
    if hashlib.sha256(css).hexdigest() != sample["sha256"]:
        raise ValueError("Changed CSS input " + sample["file"])
    return css


(out / "summary.json").unlink(missing_ok=True)
if options.stylo:
    sheets = ((sample["file"], verified_sheet(sample).decode("utf-8")) for sample in samples)
    stylo_preflight.preflight(options.stylo, options.stylo_cache, "imports", sheets, out / "stylo.json")

rows = []
with nullcontext() if options.serial or options.single else import_batch(cli) as worker:
    for index, sample in enumerate(samples, 1):
        for cls in [""] + ([sample["matched"]] if "matched" in sample else []):
            name = str(index) + ("-matched" if cls else "")
            app = template.replace(b"container card", b"container card " + cls.encode()) if cls else template
            row, rust = run(worker, name, sample, app)
            row["file"] = sample["file"]
            if index <= 11 or cls:
                empty, baseline = run(worker, name + "-empty", b"", app)
                assert not empty["check"] and not empty["emit"]
                row["emit_differs"] = rust != baseline
                if index <= 11:
                    token = effects[(index - 1) % 6]
                    expected = [token]
                    if index in (2, 8):
                        # Native button labels already center in the empty control.
                        # Pico must add centered labels at each responsive line height.
                        expected.extend(f"line_height:Some({height}),align:ui::TextAlign::Center".encode()
                                        for height in (25.5, 27.0, 28.5, 30.0, 31.5))
                    if index in (5, 11):
                        expected.extend([b"Rgb(1400316)", b"s.padding.left = length(16.0)",
                                         b"s.padding.top = length(8.0)", b"line_height:Some(20.0)"])
                    if index == 6:
                        expected.extend([b"Rgb(4336341)", b"Rgb(3876289)", b"length(40.0)"])
                    row["expected"] = [item.decode() for item in expected]
                    row["effect"] = all(item in rust and item not in baseline for item in expected)
                print(row)
                del baseline
            rows.append(row)
            del rust

    control, code = run(worker, "recovery", b"""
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
