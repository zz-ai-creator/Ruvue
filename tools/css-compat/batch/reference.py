"""Record only browser observations. Replay runs the same fixture and assertions."""
import gzip
import hashlib
import json
import os
from pathlib import Path
import sys
import re
import time

HERE = Path(__file__).resolve().parents[1]
BASE = HERE / "visual" / "windows-warp"
FONTS = ("arial.ttf", "arialbd.ttf", "arialbi.ttf", "ariali.ttf", "calibri.ttf",
         "calibrib.ttf", "consola.ttf", "segoeui.ttf", "segoeuib.ttf", "seguisb.ttf")


def unique(rows):
    result = dict(rows)
    check(len(result) == len(rows), "Duplicate reference key")
    return result


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def check(ok, error):
    if not ok:
        raise ValueError(error)


def environment():
    fonts = Path(os.environ["WINDIR"]) / "Fonts"
    return dict(platform=sys.platform, profile=os.environ.get("RUVUE_VISUAL_PROFILE"),
                warp=os.environ.get("RUVUE_LOCAL_WARP"),
                driverSha256=sha((fonts.parent/"System32/d3d10warp.dll").read_bytes()),
                fonts={n:sha((fonts/n).read_bytes()) for n in FONTS})


def local_profile():
    return (sys.platform == "win32" and not os.getenv("CI") and not os.getenv("GITHUB_ACTIONS")
            and os.getenv("RUVUE_VISUAL_PROFILE") == "windows-warp-v1"
            and os.getenv("RUVUE_LOCAL_WARP") == "10.0.19041.5794")


def prefer_baseline():
    """Use offline data only on the same local raster backend. Other profiles stay live."""
    if sys.platform != "win32" or os.getenv("CI") or os.getenv("GITHUB_ACTIONS"):
        return False
    if os.getenv("RUVUE_VISUAL_PROFILE", "windows-warp-v1") != "windows-warp-v1":
        return False
    driver = Path(os.environ["WINDIR"]) / "System32/d3d10warp.dll"
    if not driver.is_file():
        return False
    env = json.loads((BASE / "manifest.json").read_bytes(), object_pairs_hook=unique)["environment"]
    if os.getenv("RUVUE_LOCAL_WARP", env["warp"]) != env["warp"]:
        return False
    try:
        current = environment()
    except OSError:
        return False
    return all(current[k] == env[k] for k in ("platform", "driverSha256", "fonts"))


def fingerprint(cases):
    files = {p.relative_to(HERE).as_posix():sha(p.read_bytes().replace(b"\r\n", b"\n"))
             for pattern in ("*.py", "*.css", "*.rv", "cases.json", "package*.json", "batch/*.py")
             for p in HERE.glob(pattern) if not p.name.startswith(("test_", "output")) and p.name not in {
                 "verify.py", "reference.py", "run.py", "pool.py", "benchmark.py", "native_hosts.py"}}
    return sha(canonical([cases, files]))


class Observations:
    def __init__(self, root, work, recording):
        self.root, self.work, self.recording = root, work, recording
        self.rows = []
        self.cursor = 0
        self.files = {}
        self.frames = 0

    def normalized(self, value):
        if isinstance(value, BrowserObject):
            return {"handle": value.handle}
        if isinstance(value, Path):
            return self.normalized(str(value))
        if isinstance(value, str):
            return value.replace(str(self.work), "$WORK").replace(self.work.as_posix(), "$WORK")
        if isinstance(value, (list, tuple)):
            return [self.normalized(v) for v in value]
        if isinstance(value, dict):
            return {k:self.normalized(v) for k,v in value.items()}
        return value

    def call(self, obj, method, args, kwargs, prop=False):
        key = [obj.handle, method, sha(canonical(self.normalized([args, kwargs])))]
        index = self.cursor
        self.cursor += 1
        actual = None
        if self.recording:
            def unwrap(x):
                return x.actual if isinstance(x, BrowserObject) else x
            actual = getattr(obj.actual, method)
            if not prop:
                actual = actual(*map(unwrap, args), **{k:unwrap(v) for k,v in kwargs.items()})
            if isinstance(actual, bytes):
                check(actual.startswith(b"\x89PNG\r\n\x1a\n"), method)
                filename = "frames/" + sha(actual) + ".png"
                (self.root / filename).write_bytes(actual)
                self.files[filename] = sha(actual)
                payload = ["png", filename]
            elif type(actual).__module__.startswith("playwright."):
                payload = ["handle", index+1]
            else:
                payload = ["value", actual]
            self.rows.append([key, payload])
        else:
            check(index < len(self.rows) and self.rows[index][0] == key,
                  f"Reference input changed at operation {index} {method}")
            payload = self.rows[index][1]
        kind, value = payload
        if kind == "handle":
            return BrowserObject(self, value, actual)
        if kind == "png":
            self.frames += 1
            check(value in self.files and value.startswith("frames/"), value)
            data = (self.root / value).read_bytes()
            if not self.recording and kwargs.get("path"):
                path = Path(kwargs["path"]).resolve()
                check(path.is_relative_to(self.work), "Invalid screenshot output")
                path.write_bytes(data)
            return data
        check(kind == "value", kind)
        return value

    def save(self, cases, report):
        data = gzip.compress(json.dumps(self.rows, separators=(",", ":"), allow_nan=False).encode(), mtime=0)
        (self.root / "observations.json.gz").write_bytes(data)
        self.files["observations.json.gz"] = sha(data)
        meta = dict(schema="ru-visual-v1", inputsSha256=fingerprint(cases),
                    environment=dict(environment(), chrome=report["chrome"]), files=self.files,
                    cases=list(cases), frames=self.frames, inputs=report["inputs"])
        (self.root/"manifest.json").write_bytes(json.dumps(meta, indent=2).encode()+b"\n")

    def inspect(self, cases):
        meta = json.loads((self.root/"manifest.json").read_bytes(), object_pairs_hook=unique)
        fonts = BASE.parent / "fonts"
        metrics = json.loads((fonts / "metrics.json").read_bytes(), object_pairs_hook=unique)
        check(metrics["fontSha256"] == sha((fonts / "InterVariable.ttf").read_bytes())
              and metrics["chrome"] == meta["environment"]["chrome"]
              and sorted(metrics["widths"]) == sorted("HWim09")
              and b"SIL Open Font License" in (fonts / "Inter-LICENSE").read_bytes(),
              "Bundled reference font or license changed")
        check(meta["schema"] == "ru-visual-v1" and meta["cases"] == list(cases), "Changed case inventory")
        check(meta["inputsSha256"] == fingerprint(cases), "Stale reference sources")
        env = meta["environment"]
        check(env["chrome"] == json.loads((HERE/"native-goldens.json").read_bytes())["chromeVersion"]
              and env["platform"] == "win32" and env["profile"] == "windows-warp-v1"
              and env["warp"] == "10.0.19041.5794" and set(env["fonts"]) == set(FONTS),
              "Wrong visual environment")
        check(list(meta["inputs"]) == list(cases) and all(
            info["behavior"] == cases[name]["behavior"] and info["steps"] == cases[name]["steps"]
            for name,info in meta["inputs"].items()), "Wrong step inventory")
        self.files = meta["files"]
        check("observations.json.gz" in self.files, "Missing observations")
        for name, digest in self.files.items():
            check(name == "observations.json.gz" or
                  (re.fullmatch(r"frames/[0-9a-f]{64}\.png", name) and name == f"frames/{digest}.png"),
                  "Illegal reference path")
            path = (self.root / name).resolve()
            check(path.is_relative_to(self.root.resolve()) and sha(path.read_bytes()) == digest, name)
        inventory = {p.relative_to(self.root).as_posix() for p in self.root.rglob("*") if p.is_file()}
        check(inventory == {*self.files, "manifest.json"}, "Unexpected baseline files")
        self.rows = json.loads(gzip.decompress((self.root/"observations.json.gz").read_bytes()),
                               object_pairs_hook=unique)
        frames = [v for _, (kind,v) in self.rows if kind == "png"]
        check(frames and len(frames) == meta["frames"] and set(frames) == set(self.files)-{"observations.json.gz"},
              "Wrong frame inventory")
        return meta

    def load(self, cases):
        meta = self.inspect(cases)
        check(meta["environment"] == dict(environment(), chrome=meta["environment"]["chrome"]),
              "Different font or raster profile")
        return meta


class BrowserObject:
    def __init__(self, log, handle, actual):
        self.log, self.handle, self.actual = log, handle, actual

    def __getattr__(self, name):
        if name in ("context", "mouse", "keyboard", "browser_type", "version", "first", "last"):
            return self.log.call(self, name, (), {}, True)
        return lambda *a,**kw: self.log.call(self, name, a, kw)


def font_probe(browser):
    # These native Windows faces are locked by digest, not redistributed.
    families = ["Arial", "Calibri", "Consolas", "Segoe UI"]
    page = browser.new_page()
    try:
        page.set_content("".join(f'<p id="f{i}" style="font:16px &quot;{face}&quot;">Aa09</p>'
                                 for i,face in enumerate(families)))
        page.evaluate("document.fonts.ready")
        session = page.context.new_cdp_session(page)
        session.send("DOM.enable")
        session.send("CSS.enable")
        root = session.send("DOM.getDocument")["root"]["nodeId"]
        for i, face in enumerate(families):
            node = session.send("DOM.querySelector", {"nodeId":root,"selector":f"#f{i}"})["nodeId"]
            fonts = session.send("CSS.getPlatformFontsForNode", {"nodeId":node})["fonts"]
            check(len(fonts) == 1 and fonts[0]["familyName"] == face and fonts[0]["glyphCount"] == 4,
                  f"Unexpected fallback for {face}: {fonts}")
    finally:
        page.close()


def prepare(run, cases, work, report, root=BASE, browser=None):
    import browser_case
    log = Observations(root, work.resolve(), browser is not None)
    if browser is None:
        check(local_profile(), "Baseline requires the pinned local Windows WARP profile")
        meta = log.load(cases)
        browser_case.offline_verified = True
        report["chrome"] = meta["environment"]["chrome"]
    else:
        font_probe(browser)
        check(not root.exists(), "Capture requires a new directory")
        (root/"frames").mkdir(parents=True)
        report["chrome"] = browser.version
    report.update(localWarp=browser_case.local_warp(),
                  visualProfile=browser_case.PROFILE if browser_case.hosted() else None)
    layout = browser.browser_type.launch(executable_path=os.environ["RUVUE_BROWSER"]) if browser and browser_case.hosted() else None
    try:
        result = run.prepare_inputs(BrowserObject(log, 0, browser), cases, work, report,
                                    BrowserObject(log, -1, layout) if browser_case.hosted() else None)
    finally:
        if layout:
            layout.close()
    if browser is None:
        check(log.cursor == len(log.rows) and log.frames == meta["frames"], "Incomplete observations")
        check(list(report["inputs"]) == list(meta["inputs"]), "Incomplete prepared inputs")
        for key, info in report["inputs"].items():
            check(set(info) == set(meta["inputs"][key]), f"Changed evidence {key}")
            for k,v in info.items():
                check(meta["inputs"][key][k] == v, f"Changed {key}/{k}: {v} vs {meta['inputs'][key][k]}")
    else:
        log.save(cases, report)
    return result


def compare(live, offline, root):
    """Compare two actual seal reports. Do not use timing or build hits as correctness proof."""
    reports = [json.loads(p.read_bytes(), object_pairs_hook=unique) for p in (live, offline)]
    a,b = reports
    check("baseline" not in a and b["baseline"] == sha((root/"manifest.json").read_bytes()),
          "Expected live and matching offline runs")
    manifest = json.loads((root/"manifest.json").read_bytes())
    for report in reports:
        check(report["mode"] == "seal" and report["status"] == "passed", "Incomplete seal")
        check(list(report["inputs"]) == manifest["cases"] and
              set(report["generated"]["inputs"]) == set(manifest["cases"]), "Incomplete case inventory")
        for key in ("revision","cli","releaseCli","lock","renderer","chrome","visualProfile","localWarp",
                    "steps","pathComparison","rejections","fontPrime","isolated"):
            check(report[key] == a[key], f"Changed {key}")
    for left,right in ((a,b),(a["generated"],b["generated"])):
        for name, data in left["inputs"].items():
            check(data == right["inputs"][name], f"Different evidence for {name}")
    def stats(report):
        hosts = report["hosts"] + report["generated"]["hosts"]
        return dict(seconds=report["seconds"], referenceSeconds=report["referenceSeconds"],
                    hosts=len(hosts), rebuiltUnits=sum(len(h["rebuilt"]) for h in hosts),
                    fresh=sum(bool(h["cache"]["cargoFresh"]) for h in hosts))
    return dict(cases=len(a["inputs"]), steps=a["steps"], paths=a["pathComparison"],
                baselineBytes=sum(p.stat().st_size for p in root.rglob("*") if p.is_file()),
                live=stats(a), offline=stats(b))


if __name__ == "__main__":
    import argparse
    import tempfile
    import run
    p = argparse.ArgumentParser()
    p.add_argument("--compare", nargs=2, type=Path, metavar=("LIVE", "OFFLINE"))
    p.add_argument("--inspect", action="store_true", help="Check inventory and digests without a renderer")
    p.add_argument("--capture", type=Path, help="Write a fresh candidate to a new directory")
    p.add_argument("--verify", type=Path, default=BASE)
    args = p.parse_args()
    if not __debug__:
        p.error("Python assertions must be enabled")
    cases, _ = run.plan([])
    if not args.capture and not args.inspect:
        os.environ.setdefault("RUVUE_VISUAL_PROFILE", "windows-warp-v1")
        os.environ.setdefault("RUVUE_LOCAL_WARP", "10.0.19041.5794")
    if args.compare:
        Observations(args.verify, None, False).inspect(cases)
        print(json.dumps(compare(*args.compare, args.verify), indent=2))
        sys.exit()
    if args.inspect:
        meta = Observations(args.verify, None, False).inspect(cases)
        print(len(cases), "cases", meta["frames"], "browser frames")
        sys.exit()
    report = {"inputs": {}}
    start = time.perf_counter()
    (run.ROOT/"target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=run.ROOT/"target") as tmp:
        if args.capture:
            check(local_profile(), "Capture requires the pinned Windows WARP profile")
            with run.chrome(Path(os.environ["RUVUE_BROWSER"]), raster=True) as browser:
                prepare(run, cases, Path(tmp), report, args.capture, browser)
        else:
            prepare(run, cases, Path(tmp), report, args.verify)
    print("cases", len(cases), "seconds", time.perf_counter()-start)

