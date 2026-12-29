"""Collect local M9-9 evidence. Run from the workspace root on an interactive Windows desktop."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import tempfile
import statistics
import subprocess
import time

import psutil

ROOT = Path.cwd()
OUT = ROOT / "target/m99"
EXAMPLES = ROOT / "crates/ruvue-backend-ruvis/examples"
CLI = ROOT / "target/debug/ruvue.exe"
CASES = {"Layout": 9, "Settings": 9, "Recorder": 13, "Styles": 21}
MIB = 1024**2


def run(*cmd):
    return subprocess.check_output(cmd, text=True, encoding="utf-8", timeout=600)


def save(name, data):
    (OUT / (name + ".json")).write_text(json.dumps(data, indent=2), encoding="utf-8")


def cli(command, app, *args):
    data = json.loads(run(CLI, command, EXAMPLES / (app + ".rv"), "--backend", "ruvis", "--json", *args))
    assert data["ok"] and data["backend"] == "ruvis", data
    return data


def audit(*args):
    tree = run("cargo", "tree", "--locked", "--prefix", "none", *args)
    assert not re.search(r"^(?:ruvue-backend-slint|(?:i-)?slint(?:-| ))", tree, re.M)
    return sorted(set(line.split(" (")[0] for line in tree.splitlines()))


def replay():
    for app, count in {**CASES, "Components": 17, "Contracts": 8, "Bindings": 35, "Responsive": 12, "Automation": 52, "Instances": 22}.items():
        for engine in ("quickjs", "v8"):
            scenario = EXAMPLES / (app.lower() + ".json")
            result = cli("test", app, "--engine", engine, "--scenario", scenario)
            assert result["engine"] == engine and len(result["steps"]) == count
            assert all(step["ok"] for step in result["steps"])
            save(f"{app}-{engine}", result["steps"])
            print(app, engine, count, flush=True)
    for width in (480, 600, 640, 840):
        assertions = [
            {"assertStyle": {"label": "Meter", "width": width - 64}},
            {"assertStyle": {"label": "Meter", "background": "#000080" if width < 600 else "#0a5ab4"}},
            {"assertStyle": {"label": "Bar", "width": width / 2 - 32}},
            {"assertStyle": {"label": "First", "width": (width - 48) / 2}},
        ]
        scenario = OUT / f"Responsive-{width}.json"
        scenario.write_text(json.dumps(assertions), encoding="utf-8")
        for scale in (1, 2):
            opts = ["--width", str(width), "--scale", str(scale)]
            result = cli("test", "Responsive", *opts, "--scenario", scenario)
            assert len(result["steps"]) == len(assertions)
            stem = f"Responsive-{width}-{scale}"
            save(stem, cli("tree", "Responsive", *opts)["elements"])
            cli("render", "Responsive", *opts, "--output", OUT / (stem + ".png"))
    for app in ("Layout", "Styles"):
        for width in (640, 840):
            for theme in ("light", "dark"):
                ref = None
                for scale in (1, 2):
                    stem = f"{app}-{width}-{theme}-{scale}"
                    opts = ["--width", str(width), "--scale", str(scale), "--theme", theme]
                    tree = cli("tree", app, *opts)["elements"]
                    save(stem, tree)
                    png = OUT / (stem + ".png")
                    image = cli("render", app, *opts, "--output", png)
                    assert image["width"] == width * scale and png.stat().st_size > 256
                    assert tree and all(i["bounds"]["width"] >= 0 for i in tree)
                    if ref:
                        assert len(ref) == len(tree)
                        for left, right in zip(ref, tree):
                            assert all(left[k] == right[k] for k in ("template", "text", "role", "key"))
                            for k, n in left["bounds"].items():
                                assert abs(n - right["bounds"][k]) <= 1, (stem, k, left, right)
                    ref = tree
            def digest(theme):
                return hashlib.sha256((OUT / f"{app}-{width}-{theme}-1.png").read_bytes()).digest()
            assert digest("light") != digest("dark")


def builds():
    save("cli-deps", audit("-p", "ruvue-cli", "--no-default-features"))
    records = {}
    for app in ("Hello", *CASES):
        start = time.perf_counter()
        data = cli("build", app, "--release")
        seconds = time.perf_counter() - start
        binary = Path(data["executable"])
        assert data["engine"] == ("native" if app == "Hello" else "quickjs")
        folder = binary.parent
        deps = audit("--manifest-path", folder / "Cargo.toml")
        assert "slint" not in (folder / "main.rs").read_text(encoding="utf-8").lower()
        save(app + "-deps", deps)
        notices = sorted(p.name for p in folder.glob("*.txt"))
        assert {"LICENSE-Ruvue.txt", "LICENSE-Ruvis.txt"} <= set(notices)
        assert (folder / "LICENSE-Ruvue.txt").read_text(encoding="utf8") == (Path(__file__).resolve().parents[1] / "LICENSE").read_text(encoding="utf8")
        subprocess.run([binary, "--smoke"], timeout=10, check=True)
        records[app] = dict(seconds=seconds, cached=data["cached"], size=binary.stat().st_size / MIB, notices=notices)
        make_probe(app, folder)
    save("builds", records)


def make_probe(app, folder):
    # Work on copies. Only add a clock at entry and replace the first-frame close.
    for name in ([app, "Direct"] if app == "Hello" else [app]):
        host = OUT / ("probe-" + name)
        host.mkdir(exist_ok=True)
        for file in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(folder / file, host / file)
        source = (Path(__file__).with_name("direct-hello.rs.in") if name == "Direct" else folder / "main.rs").read_text(encoding="utf-8")
        assert source.count("fn main() {") == 1 and "wake.close();" in source
        source = source.replace("fn main() {", """
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
static FIRST: std::sync::Once = std::sync::Once::new();
fn main() {
    START.set(std::time::Instant::now()).unwrap();""").replace("wake.close();", """
FIRST.call_once(|| {
    println!("{}", START.get().unwrap().elapsed().as_secs_f64() * 1000.);
    std::fs::write(std::env::var_os("RUVUE_PROBE_READY").unwrap(), b"ready").unwrap();
    let signal = wake.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        signal.close();
    });
});""")
        (host / "main.rs").write_text(source, encoding="utf-8")
        # A distinct target name prevents a probe from replacing an application artifact.
        manifest = host / "Cargo.toml"
        src = manifest.read_text(encoding="utf-8")
        src = re.sub(r'(\[\[bin\]\]\s*name=)"[^"]+"', r'\1"probe-' + name + '"', src)
        manifest.write_text(src, encoding="utf-8")
        run("cargo", "build", "--locked", "--release", "--manifest-path", manifest,
            "--target-dir", OUT / "cargo" if os.getenv("RUVUE_ISOLATE_PROBES") else ROOT / "target/ruvue/ruvis/cargo")
        cache = OUT / "cargo" if os.getenv("RUVUE_ISOLATE_PROBES") else ROOT / "target/ruvue/ruvis/cargo"
        shutil.copyfile(cache / "release" / f"probe-{name}.exe", OUT / f"{name}.exe")


def measure():
    data = {k: [] for k in ("Direct", "Hello", *CASES)}
    for i in range(5):
        names = list(data)
        for name in names[i % 3:] + names[:i % 3]:
            with tempfile.TemporaryDirectory() as temp:
                ready = Path(temp) / "presented"
                env = dict(os.environ, RUVUE_PROBE_READY=str(ready))
                with psutil.Popen([str(OUT / f"{name}.exe"), "--smoke"], env=env, stdout=subprocess.PIPE, text=True) as proc:
                    sample(proc, ready, data[name])
        save("samples", data)
    for name, rows in data.items():
        print(name, "medians", [round(statistics.median(col), 3) for col in zip(*rows)], "max ms", max(r[0] for r in rows))
        assert max(r[0] for r in rows) < 1000 and max(r[1] for r in rows) < 128


def sample(proc, ready, rows):
    try:
        deadline = time.monotonic() + 5
        while not ready.exists():
            if proc.poll() is not None or time.monotonic() > deadline:
                raise RuntimeError("No usable frame")
            time.sleep(.01)
        time.sleep(.15)
        mem = proc.memory_info()
        cpu = proc.cpu_percent(interval=.8)
        line, _ = proc.communicate(timeout=5)
        assert proc.returncode == 0
        rows.append([float(line.strip()), mem.rss / MIB, mem.private / MIB, cpu])
    finally:
        if proc.poll() is None:
            proc.kill()


def integration():
    source = Path(os.environ.get("RUVIS_PATH", "vendor/ruvis"))
    if (source / "crates/ruvis").is_dir():
        source = source / "crates/ruvis"
    for app in ("Layout", "Settings", "Recorder"):
        log = run("pwsh", "-File", "tools/ruvis-hello.ps1", "-RuvisCrate",
                  source, "-Example", app, "-Smoke")
        assert "Presented" in log and "test result: ok" in log
        (OUT / (app + ".log")).write_text(log, encoding="utf-8")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("steps", nargs="*", default=["integration", "replay", "builds", "measure"])
    OUT.mkdir(exist_ok=True, parents=True)
    for step in parser.parse_args().steps:
        {"integration": integration, "replay": replay, "builds": builds, "measure": measure}[step]()
