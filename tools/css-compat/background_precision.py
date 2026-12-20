"""Separate browser gradient quantization from solid paint and stacking."""
import argparse
from io import BytesIO
from pathlib import Path
from PIL import Image
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--browser", type=Path, required=True)
args = parser.parse_args()
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width":128, "height":100})
    for alpha in ["50%", "0.5019607843137255"]:
        color = f"rgb(255 0 0 / {alpha})"
        ramp = f"linear-gradient({color},{color})"
        for name, paint in [("solid",color),("ramp",ramp),("stack","conic-gradient(transparent,transparent),"+ramp)]:
            for origin in (0,1):
                page.set_content(f"""<!doctype html><style>
                    body{{margin:0;background:blue}}
                    div{{margin-left:{origin}px;width:96px;height:96px;background:{paint}}}
                </style><div></div>""")
                crop = Image.open(BytesIO(page.screenshot())).convert("RGB").crop((origin,0,origin+96,96))
                print(alpha,name,origin,crop.getcolors(),[crop.getpixel((0,y)) for y in range(4)])
    browser.close()
