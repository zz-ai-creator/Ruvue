"""Check same-line caret damage and transient selection and IME frames."""
from pathlib import Path
import json
import sys

from PIL import Image, ImageChops

from editor_long import APP, NativeHosts, scenario


def verify(out, left, right, key):
    a, b = [Image.open(out/f"{mode}-{key}.png").convert("RGB") for mode in (left, right)]
    assert a.size == b.size
    assert ImageChops.difference(a, b).getbbox() is None, (left, right, key)


if __name__ == "__main__":
    out = Path(sys.argv[1]).resolve()
    out.mkdir(exist_ok=True, parents=True)
    (out/"App.rv").write_text(APP, encoding="utf8")
    steps = []
    frames = {3:"tail", 5:"range", 9:"preedit", 15:"commit", 17:"undo", 22:"head", 26:"return"}
    for i, step in enumerate(scenario(1000)):
        if "screenshot" not in step:
            steps.append(step)
        if i in frames:
            steps.append({"screenshot":frames[i]+".png"})
    keys = [*frames.values(), "left", "right"]
    steps.extend([{"key":"ArrowLeft"}, {"screenshot":"left.png"},
                  {"key":"ArrowRight"}, {"screenshot":"right.png"}])
    (out/"steps.json").write_text(json.dumps(steps), encoding="utf8")
    for kind, cli in zip(("full", "window"), sys.argv[2:], strict=True):
        hosts = NativeHosts()
        for mode in ("required", "off"):
            result = hosts.run(Path(cli).resolve(), out, mode)
            if result.returncode:
                raise RuntimeError((result.stdout+result.stderr)[:500])
            for key in keys:
                (out/f"{kind}-{mode}-{key}.png").write_bytes((out/f"{key}.png").read_bytes())
                verify(out, "full-required", f"{kind}-{mode}", key)
            assert ImageChops.difference(Image.open(out/"left.png").convert("RGB"),
                                         Image.open(out/"right.png").convert("RGB")).getbbox()
            assert (out/"return.png").read_bytes() == (out/"right.png").read_bytes()
            print(kind, mode, len(keys), "passed")
