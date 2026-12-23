"""Prepare Windows text rendering before strict comparisons in fresh hosts."""
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image
from native_hosts import verify_actions

# Batch execution already places css-compat before tools for its own verify.py.
if __name__ == "__main__":
    sys.path.append(str(Path(__file__).resolve().parents[1]))
from offline_batch import digest, encode, require


def prime_editor_font(cli, work, replay=None):
    # Warm Windows text rasterization in a disposable process before either
    # measured host starts. No measured input or reference pixels are reused.
    folder = work / "font-prime"
    folder.mkdir()
    source = folder / ("App.rv" if replay else "Alphabet.rv")
    styles = ("font-family:Arial;font-size:36px;font-weight:700",
              "font-family:Consolas;font-size:16px", "font-family:Consolas;font-size:18px",
              "font-size:18px", "font-family:Arial;font-size:16px",
              "font-family:Arial;font-size:22px", "font-family:Arial;font-size:24px",
              "font-family:Arial;font-size:24px;font-style:italic;font-weight:700")
    alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789"
    buttons = "".join(f'<button style="{style}">{alphabet}</button>' for style in styles)
    source.write_text('<template><window width="1600px" height="480px"><div>' + buttons +
                      '</div></window></template><style>button { display:block; width:1580px; height:56px; }</style>',
                      encoding="utf8")
    shot = folder / "alphabet.png"
    scenario = folder / "steps.json"
    steps = [{"screenshot": str(shot)}]
    scenario.write_bytes(encode(steps))
    if replay:
        replay(source, scenario, steps)
    else:
        child = subprocess.run([cli, "test", source, "--engine", "native", "--json",
                                "--scenario", scenario], stdout=subprocess.PIPE, timeout=900)
        require(not child.returncode, child.stdout[:2000])
        verify_actions(json.loads(child.stdout), steps)
    with Image.open(shot) as image:
        require(image.size == (1600, 480) and len(image.convert("RGB").getcolors(image.width * image.height)) > 10,
                "Missing editor font rasterization")
    return digest(shot.read_bytes())


if __name__ == "__main__":
    print(prime_editor_font(Path(sys.argv[1]).resolve(strict=True), Path("target").resolve()))
