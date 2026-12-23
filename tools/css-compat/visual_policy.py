"""Cross-renderer regions. The native regression baseline is checked separately."""
from contextlib import contextmanager
from contextvars import ContextVar
from collections import OrderedDict
import hashlib
import io
import time
import json
import math

from PIL import Image, ImageChops, ImageFilter, ImageStat


# Process-local, content-addressed raw RGB. PNG files remain the audit evidence.
class ReferencePixels:
    def __init__(self, limit=32 << 20):
        self.frames = OrderedDict()
        self.limit = limit
        self.stats = dict(hits=0, decoded=0, bytes=0, decodeNs=0)

    def __call__(self, path):
        data = path.read_bytes()
        key = hashlib.sha256(data).digest()
        if key in self.frames:
            self.frames.move_to_end(key)
            self.stats["hits"] += 1
            size, pixels = self.frames[key]
            return Image.frombytes("RGB", size, pixels)
        start = time.perf_counter_ns()
        with Image.open(io.BytesIO(data)) as source:
            image = source.convert("RGB")
        self.stats["decodeNs"] += time.perf_counter_ns() - start
        self.stats["decoded"] += 1
        if image.width * image.height * 3 <= self.limit:
            pixels = image.tobytes()
            while self.stats["bytes"] + len(pixels) > self.limit:
                _, (_, old) = self.frames.popitem(last=False)
                self.stats["bytes"] -= len(old)
            self.frames[key] = (image.size, pixels)
            self.stats["bytes"] += len(pixels)
        return image


reference_rgb = ReferencePixels()


def require(ok, detail):
    if not ok:
        raise AssertionError(detail)


# Only a verified replay may opt into structural comparisons. Standalone
# checks and frames without a reviewed native reference stay exact.
_active = ContextVar("visual-frame", default=None)


@contextmanager
def replay(record, expected):
    if expected is None:
        yield
        return
    for key in ("files", "scenario", "pixels", "chrome"):
        require(record[key] == expected[key], ("visual baseline mismatch", key, record[key]))
    evidence = []
    token = _active.set(evidence)
    try:
        yield
        record["visual"] = evidence
    finally:
        _active.reset(token)


def reviewing():
    return _active.get() is not None


def regions(page):
    """Capture actual text ranges and checked controls before leaving this state."""
    return page.evaluate("""() => {
        const regions = [];
        const add = (kind, rect, em=0) => {
            if (rect.width && rect.height)
                regions.push([kind,rect.left,rect.top,rect.right,rect.bottom,em]);
        };
        const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        while (walker.nextNode()) {
            const text = walker.currentNode;
            if (!text.textContent.trim()) continue;
            const style = getComputedStyle(text.parentElement);
            if (style.visibility !== 'visible') continue;
            const range = document.createRange();
            range.selectNodeContents(text);
            let clip = [0, 0, innerWidth, innerHeight];
            for (let node=text.parentElement; node; node=node.parentElement) {
                const s=getComputedStyle(node), r=node.getBoundingClientRect();
                const widths=["Left","Top","Right","Bottom"].map(side=>parseFloat(s["border"+side+"Width"]));
                if (!widths.some(Boolean)) continue;
                clip=[Math.max(clip[0],Math.ceil(r.left+widths[0])),
                      Math.max(clip[1],Math.ceil(r.top+widths[1])),
                      Math.min(clip[2],Math.floor(r.right-widths[2])),
                      Math.min(clip[3],Math.floor(r.bottom-widths[3]))];
            }
            for (const rect of range.getClientRects()) {
                if (rect.width && rect.height)
                    regions.push(["glyph",rect.left,rect.top,rect.right,rect.bottom,parseFloat(style.fontSize),clip]);
            }
        }
        for (const input of document.querySelectorAll("input[type=checkbox]:checked")) {
            const style = getComputedStyle(input);
            if (style.visibility === "visible" && style.opacity !== "0" && style.appearance !== "none")
                add("check", input.getBoundingClientRect());
        }
        return regions;
    }""")


def peak(image):
    r, g, b = image.split()
    return ImageChops.lighter(ImageChops.lighter(r, g), b)


def measure(a, b):
    require(a.size == b.size and a.mode == b.mode == "RGB", "RGB viewport mismatch")
    delta = ImageChops.difference(a, b)
    values = peak(delta)
    changed = a.width*a.height-values.histogram()[0]
    mae = sum(ImageStat.Stat(delta).mean)/3
    # Diagnostic bands only. Exact, glyph, edge and blur assertions stay independent.
    band = "exact" if not changed else "low" if mae <= .5 else "medium" if mae <= 1.5 else "high"
    return dict(bounds=values.getbbox(), changed=changed, maeBand=band,
                maximum=values.getextrema()[1], mae=round(mae, 5))


def glyph(a, b, em):
    # The text fixtures use a flat, common paper. Compare bounds, total
    # contrast and coarse ink distribution in place, without realignment.
    backgrounds = [max(im.getcolors(im.width*im.height))[1] for im in (a, b)]
    require(backgrounds[0] == backgrounds[1], ("text background", backgrounds))
    paper = Image.new("RGB", a.size, backgrounds[0])
    inks = [peak(ImageChops.difference(im, paper)) for im in (a, b)]
    bounds = [ink.point(lambda v: 255 if v >= 48 else 0).getbbox() for ink in inks]
    require(all(bounds), ("missing glyphs", bounds))
    # Compare ink hue independent of subpixel text coverage.
    vectors = [[v-bg for v,bg in zip(ImageStat.Stat(im).mean, backgrounds[0])] for im in (a, b)]
    require(all(any(rgb) for rgb in vectors), "no net contrast")
    hues = [[v / max(map(abs, rgb)) for v in rgb] for rgb in vectors]
    require(max(abs(x-y) for x,y in zip(*hues)) <= .12, ("ink color", hues))
    limit = max(1, math.ceil(em / 4))
    require(max(abs(x-y) for x,y in zip(*bounds)) <= limit, ("ink bounds", bounds))
    masses = [ImageStat.Stat(i).sum[0] for i in inks]
    require(min(masses) >= .5*max(masses), ("ink mass", masses))
    tiles = [ink.resize((4, 2), Image.Resampling.BOX) for ink in inks]
    error = ImageStat.Stat(ImageChops.difference(*tiles)).sum[0]
    require(error <= .5*sum(ImageStat.Stat(t).sum[0] for t in tiles), ("ink distribution", error))
    return dict(ink=bounds, mass=masses)


def edges(a, b):
    # A subpixel difference is admissible only on a real edge in BOTH
    # images. Even a one-level change in a flat interior must fail.
    def edge(im):
        return peak(ImageChops.difference(im.filter(ImageFilter.MaxFilter(3)),
                                         im.filter(ImageFilter.MinFilter(3)))).point(lambda x: 255 if x else 0)
    delta = peak(ImageChops.difference(a,b))
    common = ImageChops.darker(edge(a),edge(b))
    require(not ImageChops.subtract(delta,common).getbbox(), "flat control fill changed")
    require(delta.getextrema()[1] <= 64 and ImageStat.Stat(delta).mean[0] <= 8, "control edge drift")


def shadow(a, b):
    # Blur kernels may round differently. Keep solid fills and hard
    # boundaries exact, and compare the integrated shadow contrast.
    for frame in (a,b):
        require(all(lo < 128 and hi == 255 for lo,hi in frame.getextrema()), "missing shadow contrast")
    delta = peak(ImageChops.difference(a,b))
    require(delta.getextrema()[1] <= 4 and ImageStat.Stat(delta).mean[0] <= .5, "blur drift")
    for frame in (a,b):
        r,g,blue = frame.split()
        neutral = ImageChops.lighter(ImageChops.difference(r,g), ImageChops.difference(r,blue))
        require(not ImageChops.multiply(delta, neutral.point(lambda x: 255 if x else 0)).getbbox(),
                "solid foreground changed")


def compare(a, b, zones, clip=None):
    """Keep all undecorated pixels exact and report raw differences."""
    require(a.size == b.size and a.mode == b.mode == "RGB", "RGB viewport mismatch")
    clip = clip or (0, 0, a.width, a.height)
    left, top, right, bottom = clip
    require(0 <= left < right <= a.width and 0 <= top < bottom <= a.height, "bad clip")
    if not reviewing():
        delta = ImageChops.difference(a.crop(clip), b.crop(clip))
        if not delta.getbbox():
            return
    stats = measure(a.crop(clip),b.crop(clip))
    evidence = _active.get()
    if evidence is None:
        require(not stats["changed"], stats)
        return
    stats.update(clip=clip, regions=[])
    evidence.append(stats)
    remaining = ImageChops.difference(a,b)
    for kind,x,y,r,d,em,*limits in zones:
        inner = limits[0] if limits else clip
        pad = math.ceil(em/4) if kind == "glyph" else 0
        rect = (max(left,inner[0],math.floor(x)-pad),max(top,inner[1],math.floor(y)-pad),
                min(right,inner[2],math.ceil(r)+pad),min(bottom,inner[3],math.ceil(d)+pad))
        if rect[2] <= rect[0] or rect[3] <= rect[1]:
            continue
        source, target = a.crop(rect), b.crop(rect)
        metric = measure(source,target)
        stats["regions"].append(dict(kind=kind, rect=rect, metrics=metric))
        if metric["changed"]:
            if kind == "glyph":
                metric.update(glyph(source,target,em))
            elif kind == "check":
                edges(source,target)
            elif kind == "blur":
                shadow(source,target)
            else:
                raise AssertionError(kind)
        remaining.paste((0,0,0),rect)
    require(not remaining.crop(clip).getbbox(), ("outside reviewed regions", stats))
    print("visual", json.dumps(stats), flush=True)
