"""Compare incremental and full synchronization on a deterministic preview."""
import argparse
import json
from pathlib import Path
import subprocess


def capture(binary, steps, theme, scale, full):
    opts = dict(command="measure", fullSync=full, verifyFrames=True, theme=theme, scale=scale)
    output = subprocess.run([binary.resolve(), json.dumps(opts)], input=json.dumps(steps) + "\n",
                            capture_output=True, text=True, encoding="utf8", timeout=120)
    if output.returncode:
        raise RuntimeError(output.stderr)
    ready, frames, done = map(json.loads, output.stdout.splitlines())
    if "readyMs" not in ready or not done["done"] or len(frames) != len(steps):
        raise ValueError("Incomplete scenario")
    return [{k: item[k] for k in ("frame", "elements", "events")} for item in frames]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("scenario", type=Path)
    args = parser.parse_args()
    data = json.loads(args.scenario.read_bytes())
    steps = data["steps"] if isinstance(data, dict) else data
    if not steps:
        parser.error("Expected at least one action")
    for theme in ("light", "dark"):
        for scale in (1, 2):
            reference = capture(args.binary, steps, theme, scale, True)
            actual = capture(args.binary, steps, theme, scale, False)
            for i, (a, b) in enumerate(zip(actual, reference, strict=True), 1):
                for key in a:
                    if a[key] != b[key]:
                        raise ValueError(f"{theme} {scale}x step {i} mismatched {key}")
            print(theme, scale, len(actual), "matched")


if __name__ == "__main__":
    main()
