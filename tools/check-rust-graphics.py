"""Exercise real native view edits, drawing lifetime, camera updates and DPI."""
import argparse
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "apps/cli/tests/fixtures/rust/graphics/App.rv"


def verify(path, index, scale, pad):
    with Image.open(path) as image:
        rgb = image.convert("RGB")
    visible = index not in (3, 4, 6)
    for row in range(2):
        top = 40 + row * 96
        crop = rgb.crop(tuple(n * scale for n in (0, top, 180, top + 96)))
        expected = Image.new("RGB", crop.size, "#ffffff")
        if visible:
            expected.paste("#161616", (0, 0, *crop.size))
            expected.paste("#ffffff", tuple(n * scale for n in (2, 2, 178, 94)))
            x = 10 + pad + (40 if index == 2 and row == 0 else 0)
            y = 10 + pad
            color = "#1278cb" if index in (1, 2) else "#d13042"
            expected.paste(color, tuple(n * scale for n in (x, y, x + 24, y + 24)))
        if crop.tobytes() != expected.tobytes():
            crop.save(path.with_suffix(f".{row}.actual.png"))
            expected.save(path.with_suffix(f".{row}.expected.png"))
            raise AssertionError((path, row))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--renderer", choices=["software", "gpu"], default="software",
                        help="gpu also requires hardware presentation after the software pixel checks")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True)
    trace = runpy.run_path(str(ROOT / "tools/check-rust-view.py"))
    source = output / "trace.rs"
    source.write_text(trace["WRAPPER"])
    wrapper = output / ("trace.exe" if os.name == "nt" else "trace")
    subprocess.run(["rustc", "--edition=2024", source, "-o", wrapper], check=True)
    entry = output / "App.rv"
    initial = SOURCE.read_text(encoding="utf-8")
    baseline = None
    for name, pad, source in [
        ("initial", 3, initial),
        ("template", 3, initial.replace('title="Graphics"', 'title="Artwork"').replace(
            'alternate ? blue : red', '!alternate ? red : blue')),
        ("css", 7, initial.replace('padding:3px', 'padding:7px')),
        ("resize", 3, initial.replace('class="box"', 'class="box" :class="{ wide: alternate }"')
         .replace('.box { width:180px;', '.box.wide { width:180px; } .box { width:18px; transition:width 200ms linear;')),
    ]:
        entry.write_text(source, encoding="utf-8")
        for scale in (1, 2):
            case = output / f"{name}-{scale}"
            case.mkdir()
            log = case / "rustc.log"
            log.write_text("")
            scenario = case / "test.json"
            steps = []
            for target in ("Swap", "Pan", "Hide", "Mount", "Zoom", None, "Swap"):
                steps.extend([{"key": "Tab"}, {"assertFocused": target}])
            for i, action in enumerate([None, "Swap", "Pan", "Hide", "Swap", "Hide", "Mount", "Mount"]):
                if action:
                    steps.append({"click": action})
                if i in (0, 2, 7):
                    dx = 40 if i == 2 else 0
                    shape = 2**64 - 1 if i == 2 else 1
                    steps.extend([{"doubleClick": [18 + pad + dx, 58 + pad]},
                                  {"assertVisible": f"Hit {shape} at 16.0,16.0"},
                                  {"doubleClick": [145, 80]},
                                  {"assertVisible": f"Hit {shape} at 16.0,16.0"}])
                steps.append({"screenshot": str(case / f"{i}.png")})
            steps.extend([{"click": "Swap"}, {"click": "Zoom"},
                          {"doubleClick": [74 + pad, 74 + pad]},
                          {"assertVisible": f"Hit {2**64 - 1} at 16.0,16.0"}])
            if name == "resize":
                steps = [{"click": "Swap"}]
                for index in range(3):
                    if index:
                        steps.append({"advanceMs": 100})
                    steps.append({"screenshot": str(case / f"{index}.png")})
            scenario.write_text(json.dumps(steps))
            result = subprocess.run([args.cli.resolve(), "test", entry, "--engine", "native", "--scale",
                                     str(scale), "--scenario", scenario, "--json"],
                                    env=dict(os.environ, RUSTC_WRAPPER=str(wrapper), TRACE_FILE=str(log)),
                                    capture_output=True, timeout=180)
            (case / "result.json").write_bytes(result.stdout)
            assert not result.returncode, (result.stdout[-800:], result.stderr[-800:])
            data = json.loads(result.stdout)
            assert data["ok"] and not data["requiresVm"] and len(data["steps"]) == len(steps)
            fingerprint = trace["fingerprint"](Path(data["executable"]))
            if baseline is None:
                baseline = fingerprint
            else:
                assert not data["rebuilt"] and baseline == fingerprint, data["rebuilt"]
                assert not [line for line in log.read_text().splitlines() if line.endswith(" false")]
            if name == "resize":
                for i, width in enumerate((18, 99, 180)):
                    with Image.open(case / f"{i}.png") as image:
                        rgb = image.convert("RGB")
                    for y in (61, 157):
                        line = [rgb.getpixel((x * scale, y * scale)) for x in range(180)]
                        assert line[width-1] == (22, 22, 22), (case, i, y, "edge")
                        assert [x for x, c in enumerate(line) if c == (18, 120, 203)] == list(range(13, min(37, width-5))), (case, i, y, "content")
                print(name, scale, "6 animated widths", flush=True)
                continue
            for i in range(8):
                verify(case / f"{i}.png", i, scale, pad)
            print(name, scale, "16 exact crops", flush=True)

    if args.renderer == "gpu":
        result = subprocess.run([args.cli.resolve(), "run", SOURCE, "--engine", "native",
                                 "--renderer", args.renderer, "--smoke", "--json"],
                                env=dict(os.environ, RUVUE_GRAPHICS_TRACE="1"),
                                capture_output=True, timeout=180)
        (output / "gpu.json").write_bytes(result.stdout)
        (output / "gpu.log").write_bytes(result.stderr)
        log = result.stderr.decode(errors="replace")
        assert result.returncode == 0 and not json.loads(result.stdout)["requiresVm"], log[-800:]
        assert "canvas Paths(1)" in log and re.search(r"drawing paths=[1-9]\d* bitmap=0", log), log
        assert "canvas Bitmap" not in log and not re.search(r"bitmap=[1-9]", log), log
        assert re.search(r"graphics-present paths=2 readback=0 uploads=\d+ renderer=[^\r\n]*\S", log), log
        print(log)


if __name__ == "__main__":
    main()
