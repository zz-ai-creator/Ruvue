"""Compare computed CSS with Stylo. Exit 0 for a match, 1 for differences, 2 for bad input."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
EXE = ".exe" if os.name == "nt" else ""
DEFAULT = HERE / "target" / "release" / ("css-reference" + EXE)


def batch(exe, requests):
    data = "".join(json.dumps(req, ensure_ascii=False) + "\n" for req in requests)
    process = subprocess.run([Path(exe).resolve()], input=data.encode(), capture_output=True, timeout=90)
    if process.returncode:
        reason = process.stderr.decode(errors="replace")[-800:]
        raise ValueError(f"{exe} exited with {process.returncode}: {reason}")
    replies = [json.loads(line) for line in process.stdout.splitlines()]
    if len(requests) != len(replies):
        raise ValueError("incomplete response")
    for reply in replies:
        if "error" in reply:
            raise ValueError(reply["error"])
    return replies


def color(text):
    """Compare common in-gamut sRGB spellings as 8-bit RGBA. Leave other values alone."""
    if text == "transparent":
        return "#00000000"
    if re.fullmatch("#[0-9A-Fa-f]{3,4}", text):
        text = "#" + "".join(c * 2 for c in text[1:])
    if re.fullmatch("#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?", text):
        return text.lower() + ("ff" if len(text) == 7 else "")
    srgb = re.fullmatch(
        r"color\(srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*/\s*([\d.]+))?\)", text
    )
    if srgb:
        channels = [float(c or 1) for c in srgb.groups()]
        if all(0 <= c <= 1 for c in channels):
            return "#" + bytes(int(255 * c + 0.5) for c in channels).hex()
    rgb = re.fullmatch(r"rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*(\d*\.?\d+))?\)", text)
    if rgb:
        parts = [int(s) for s in rgb.groups()[:3]]
        alpha = float(rgb[4] or 1)
        if all(0 <= x <= 255 for x in parts) and 0 <= alpha <= 1:
            return "#" + bytes([*parts, int(alpha * 255 + 0.5)]).hex()
    return text


def index(rows):
    result = {}
    for row in rows:
        key = (row["selector"], row["index"], row["property"])
        selector, position, prop = key
        if not isinstance(selector, str) or not isinstance(prop, str) or type(position) is not int or position < 0:
            raise ValueError(f"invalid observation {key}")
        if key in result:
            raise ValueError(f"duplicate observation {key}")
        value = row["value"]
        if not isinstance(value, str) or not value.strip():
            raise ValueError(f"empty or unknown value for {key}")
        result[key] = color(value) if prop == "color" or prop.endswith("-color") else value
    return result


def compare(reference, actual):
    expected = index(reference["observations"])
    observed = index(actual["observations"])
    return [
        dict(selector=key[0], index=key[1], property=key[2],
             stylo=expected.get(key), actual=observed.get(key))
        for key in sorted(set(expected) | set(observed))
        if expected.get(key) != observed.get(key)
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("request", type=Path)
    parser.add_argument("--actual", type=Path, help="JSON object containing observations")
    parser.add_argument("--exe", type=Path, default=DEFAULT)
    args = parser.parse_args()
    request = json.loads(args.request.read_text(encoding="utf-8-sig"))
    reference, = batch(args.exe, [request])
    failed = bool(reference["diagnostics"])
    if args.actual:
        if not reference["observations"]:
            raise ValueError("no observations requested")
        actual = json.loads(args.actual.read_text(encoding="utf-8-sig"))
        reference["differences"] = compare(reference, actual)
        failed |= bool(reference["differences"])
    else:
        index(reference["observations"])
    print(json.dumps(reference, ensure_ascii=False, indent=2))
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, KeyError, TypeError, subprocess.TimeoutExpired) as error:
        print(str(error), file=sys.stderr)
        sys.exit(2)
