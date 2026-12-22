"""Check full-frame parity and print per-action medians in microseconds."""
from pathlib import Path
from statistics import median
import sys

from PIL import Image, ImageChops
from editor_long import scenario


def times(folder, n, mode):
    length = len(scenario(n))
    data = (folder / f"{n}-{mode}.txt").read_text().splitlines()
    assert data and len(data) % length == 0
    values = [[] for _ in range(length)]
    for i, line in enumerate(data):
        step, us = map(int, line.split())
        assert step == i % length
        values[step].append(us)
    return [median(v) for v in values]


if __name__ == "__main__":
    baseline, candidate = map(Path, sys.argv[1:3])
    mismatches = []
    for n in map(int, sys.argv[3:] or [1000, 10000]):
        for mode in ("required", "off"):
            a, b = [times(folder, n, mode) for folder in (baseline, candidate)]
            for i in (1, 4, 7, 10, 14, 16, 18, 21, 24):
                print(n, mode, i, a[i], b[i])
            for frame in ("tail", "head", "return"):
                name = f"{n}-{mode}-{frame}.png"
                pair = [Image.open(folder / name).convert("RGB") for folder in (baseline, candidate)]
                assert pair[0].size == pair[1].size
                bounds = ImageChops.difference(*pair).getbbox()
                if bounds:
                    colors = ImageChops.difference(*pair).getcolors(pair[0].width * pair[0].height)
                    mismatches.append((name, bounds, sum(count for count, rgb in colors if any(rgb))))
                else:
                    print(name, "identical")
    assert not mismatches, mismatches
