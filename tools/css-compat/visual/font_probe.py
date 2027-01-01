"""Generate an independent Canvas metric oracle using the distributable face."""
import base64
import hashlib
import json
import os
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import browser_case


def probe(browser):
    face = (HERE/"fonts/InterVariable.ttf").read_bytes()
    page = browser.new_page()
    try:
        widths = page.evaluate("""async bytes => {
            const face = await new FontFace("RuReference", Uint8Array.from(atob(bytes), c => c.charCodeAt(0))).load();
            document.fonts.add(face);
            const ctx = document.createElement("canvas").getContext("2d");
            ctx.font = '128px "RuReference"';
            if (!document.fonts.check(ctx.font)) throw Error("Missing test font");
            return Object.fromEntries([..."HWim09"].map(c => [c, ctx.measureText(c).width]));
        }""", base64.b64encode(face).decode())
    finally:
        page.close()
    return dict(chrome=browser.version, fontSha256=hashlib.sha256(face).hexdigest(), widths=widths)


if __name__ == "__main__":
    with browser_case.chrome(Path(os.environ["RUVUE_BROWSER"]), raster=True) as browser:
        data = probe(browser)
        if data != probe(browser):
            raise ValueError("Unstable font metrics")
    with Path(sys.argv[1]).open("x", encoding="utf8", newline="\n") as stream:
        print(json.dumps(data, indent=2), file=stream)

