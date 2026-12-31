"""Compare component trees and native renders across development and release builds."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time

from PIL import Image, ImageChops


def fingerprint(source, watched):
    suffixes = ("*.rv", "*.vue", "*.ruvue")
    paths = {p for pattern in suffixes for p in source.parent.glob(pattern)}
    for directory in watched:
        if not directory.is_dir():
            raise ValueError(f"Missing source directory {directory}")
        paths.update(p for pattern in suffixes for p in directory.rglob(pattern))
    return {p: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}


def run(cli, source, output, theme, scale, mode):
    def invoke(action, *extra):
        args = [cli, action, source, "--backend", "ruvis", "--engine", "native", *(["--release"] if mode=="release" else []),
                "--theme", theme, "--scale", str(scale), "--json", *extra]
        proc = subprocess.run(args, capture_output=True, encoding="utf8", timeout=300)
        (output / f"{mode}-{action}.json").write_text(proc.stdout, encoding="utf8")
        if proc.returncode:
            raise RuntimeError(proc.stdout or proc.stderr)
        data = json.loads(proc.stdout)
        if not data["ok"] or data["engine"] != "native":
            raise RuntimeError(f"{action} must use {mode} for a native component")
        return data

    snapshot = invoke("tree")
    tree = snapshot["elements"]
    if len(tree) < 2:
        raise RuntimeError("Expected a mounted component")
    image = output / f"{mode}.png"
    render = invoke("render", "--output", image)
    if render["executable"] != snapshot["executable"]:
        raise RuntimeError("Preview changed between tree and render")
    with Image.open(image) as rendered:
        return tree, rendered.convert("RGBA")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path)
    parser.add_argument("--watch", type=Path, action="append", default=[])
    parser.add_argument("--cli", default="ruvue")
    parser.add_argument("--output", type=Path, default=Path("target/component-matrix"))
    args = parser.parse_args()
    root = args.output / str(time.time_ns())
    root.mkdir(parents=True)
    print(root, flush=True)
    report = root / "report.json"
    cases = []
    report.write_text('{"status":"incomplete"}', encoding="utf8")
    for index, source in enumerate(args.sources):
        inputs = fingerprint(source, args.watch)
        digest = inputs[source]
        for theme in ("light", "dark"):
            for scale in (1, 2):
                output = root / f"{index}-{theme}-{scale}"
                output.mkdir()
                engines = [run(args.cli, source.resolve(), output, theme, scale, e)
                           for e in ("dev", "release")]
                if fingerprint(source, args.watch) != inputs:
                    raise RuntimeError(f"Source changed during capture for {source}")
                (tree, image), (other, reference) = engines
                equal = image.size == reference.size and image.tobytes() == reference.tobytes()
                if not equal and image.size == reference.size:
                    diff = ImageChops.difference(image, reference)
                    diff.save(output / "diff.png")
                    diff.convert("RGB").save(output / "diff-rgb.png")
                case = dict(source=source.name, sha256=digest, directory=output.name,
                            theme=theme, scale=scale, elements=len(tree), tree=tree == other,
                            pixels=equal)
                cases.append(case)
                print(case, flush=True)
    ok = all(c["tree"] and c["pixels"] for c in cases)
    report.write_text(json.dumps(dict(status="passed" if ok else "failed", cases=cases),
                                 indent=2), encoding="utf8")
    if not ok:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
