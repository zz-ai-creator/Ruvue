"""One native test process and one Chrome page. No processes are restarted on failure."""

import base64
import io
import json
import subprocess
from contextlib import contextmanager

import psutil
from PIL import Image, ImageChops

SIZE = (320, 140)
PHASES = ("base", "changed", "reset")
FRAME_BYTES = SIZE[0] * SIZE[1] * 4
BOXES = [(x, 0, x + 96, 96) for x in (0, 104, 208)]


@contextmanager
def native(exe, folder, env):
    with subprocess.Popen(
        [exe, "batch_driver", "--nocapture", "--test-threads=1"],
        cwd=folder,
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
    ) as proc:
        try:
            for line in proc.stdout:
                if line == f"READY {proc.pid}\n".encode():
                    break
            else:
                raise RuntimeError("Missing Ruvue driver handshake")
            yield proc
            proc.stdin.close()
            tail = proc.stdout.read()
            if proc.wait() or b"1 passed" not in tail:
                raise RuntimeError(tail[-1024:])
        finally:
            if proc.poll() is None:
                proc.kill()


def send(proc, source):
    proc.stdin.write(json.dumps(source).encode() + b"\n")
    proc.stdin.flush()


def receive(proc, sequence):
    header = proc.stdout.readline().split()
    if len(header) != 4 or header[:2] != [b"FRAME", str(sequence).encode()]:
        raise RuntimeError(f"Bad response at {sequence}: {header}")
    return read_frames(proc), int(header[2]), int(header[3])


def read_frames(proc):
    frames = proc.stdout.read(len(PHASES) * FRAME_BYTES)
    if len(frames) != len(PHASES) * FRAME_BYTES:
        raise RuntimeError("Truncated native frame")
    return frames


def native_image(frames, index):
    start = FRAME_BYTES * index
    return Image.frombytes("RGB", SIZE, frames[start : start + FRAME_BYTES], "raw", "BGRX")


class Chrome:
    def __init__(self, browser):
        self.session = browser.new_browser_cdp_session()
        self.pid = self.browser_pid()
        self.page = browser.new_page(viewport=dict(zip(("width", "height"), SIZE)), device_scale_factor=1)
        self.cdp = self.page.context.new_cdp_session(self.page)

    def browser_pid(self):
        info = self.session.send("SystemInfo.getProcessInfo")["processInfo"]
        (pid,) = (item["id"] for item in info if item["type"] == "browser")
        return pid

    def render(self, html):
        # Only self-contained, script-free triplets. Replace the entire document.
        self.page.set_content(html)
        frames = []
        for phase in PHASES:
            if phase == "changed":
                self.page.keyboard.press("Tab")
            if phase != "base":
                self.page.keyboard.press("Space")
            state = self.page.evaluate("""async () => {
                await document.fonts.ready;
                const box = document.querySelector('input');
                return [box.checked, document.activeElement === box,
                        document.getAnimations().some(a=>a.playState==='running')];
            }""")
            if state != [phase == "changed", phase != "base", False]:
                raise RuntimeError(f"Unexpected Chrome input or animation in {phase}: {state}")
            data = self.cdp.send("Page.captureScreenshot", {"format": "png", "fromSurface": True})
            image = Image.open(io.BytesIO(base64.b64decode(data["data"], validate=True))).convert("RGB")
            if image.size != SIZE:
                raise RuntimeError(f"Unexpected viewport {image.size}")
            frames.append(image)
        return frames


def check_pixels(actual, expected, folder, regions=BOXES):
    """Exact equality within the same regions as paint_triplet. Encode only failures."""
    if expected.size != SIZE or actual.size != SIZE:
        raise RuntimeError("Image dimensions do not match")
    for box in regions:
        if actual.crop(box).tobytes() != expected.crop(box).tobytes():
            folder.mkdir(parents=True, exist_ok=True)
            actual.save(folder / "actual.png")
            expected.save(folder / "expected.png")
            diff = ImageChops.difference(actual, expected)
            diff.save(folder / "diff.png")
            raise RuntimeError(f"Pixel mismatch {box} at {diff.crop(box).getbbox()}, see {folder}")


def resources(pid, tree=False):
    root = psutil.Process(pid)
    processes = [root] + (root.children(recursive=True) if tree else [])
    stats = {"pid": pid, "processes": 0, "rss": 0, "private": 0, "threads": 0, "handles": 0}
    for proc in processes:
        try:
            with proc.oneshot():
                mem = proc.memory_info()
                handles = proc.num_handles() if hasattr(proc, "num_handles") else proc.num_fds()
                threads = proc.num_threads()
        except psutil.NoSuchProcess:
            if proc.pid == pid:
                raise
            continue
        stats["rss"] += mem.rss
        stats["private"] += getattr(mem, "private", 0)
        stats["handles"] += handles
        stats["threads"] += threads
        stats["processes"] += 1
    return stats
