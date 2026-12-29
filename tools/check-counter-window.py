"""Measure matched button requests through presentation on native windows."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import time

source = runpy.run_path(str(Path(__file__).with_name("check-counter-paths.py")))


def digest(file):
    return sha256(file.read_bytes()).hexdigest()


def frozen(cli, root, release, renderer):
    """Verify every input before timing a separately built matrix."""
    manifest = json.loads((root / "hosts.json").read_bytes())
    if manifest["cli"] != digest(cli) or manifest["release"] != release:
        raise ValueError("CLI or build profile changed")
    if manifest["requestedRenderer"] != renderer:
        raise ValueError("Renderer changed")
    if list(manifest["hosts"]) != ["-".join(case) for case in configurations()]:
        raise ValueError("Incomplete or reordered matrix")
    jobs = []
    for name, recorded in manifest["hosts"].items():
        folder = root / name
        data = json.loads((folder / "build.json").read_bytes())
        if data["requestedRenderer"] != renderer:
            raise ValueError(f"Wrong renderer: {folder}")
        if data["hostCache"]["profile"] != ("release" if release else "dev"):
            raise ValueError(f"Wrong build profile: {folder}")
        host = Path(data["executable"])
        files = dict(binary=host, app=folder/"App.rv", caption=folder/"Caption.rv")
        if recorded["view"] is not None:
            files["view"] = Path(data["view"])
        for key, path in files.items():
            if folder not in path.resolve().parents or digest(path) != recorded[key]:
                raise ValueError(f"Changed probe input: {path}")
        jobs.append((folder, host))
    return jobs


def configurations():
    cases = [("rust", "native", "native")]
    cases.extend((lang, path, engine) for lang in ("js", "ts")
                 for path in ("legacy", "mixed") for engine in ("quickjs", "v8"))
    return cases


def prepare(cli, root, release, renderer):
    manifest = {}
    for lang, path, engine in configurations():
        folder = root / f"{lang}-{path}-{engine}"
        folder.mkdir()
        script = source["RUST"] if lang == "rust" else source["SCRIPT"].replace("LANG", lang)
        (folder / "App.rv").write_text(source["VIEW"] + script)
        child = source["CAPTION"]
        if path != "legacy":
            child += '\n<script lang="rust">type State = i32;</script>'
        (folder / "Caption.rv").write_text(child)
        env = dict(os.environ, RUVUE_DEV_HOST="off", RUVUE_DESKTOP_PROBE="counter",
                   RUVUE_OUTPUT_DIR=str(folder))
        cmd = [cli, "build", "App.rv", "--json", "--renderer", renderer, "--engine", engine]
        if release:
            cmd.append("--release")
        data, _ = source["run"](folder, "build", cmd, env)
        assert data["requestedRenderer"] == renderer
        assert data["desktopProbe"] and data["engine"] == engine
        assert data["execution"] == ("compiled" if path == "legacy" else "rust-view")
        host = Path(data["executable"])
        assert folder in host.parents
        manifest[folder.name] = dict(binary=digest(host), bytes=host.stat().st_size,
                                     view=digest(Path(data["view"])) if path != "legacy" else None,
                                     app=digest(folder / "App.rv"), caption=digest(folder / "Caption.rv"))
        print(folder.name, manifest[folder.name]["binary"], flush=True)
    (root / "hosts.json").write_text(json.dumps(dict(cli=digest(cli), release=release, requestedRenderer=renderer, hosts=manifest), indent=2))


def launch(folder, host, index, steps, renderer):
    log = folder / f"{index}.jsonl"
    with log.open("xb") as out, log.with_suffix(".stderr").open("xb") as err:
        start = time.perf_counter_ns()
        with subprocess.Popen([host, "--desktop-probe"], stdout=out, stderr=err, cwd=folder,
                              env=dict(os.environ, RUVUE_COUNTER_STEPS=str(steps))) as child:
            try:
                while not log.stat().st_size:
                    if child.poll() is not None or time.perf_counter_ns() - start > 20_000_000_000:
                        break
                    time.sleep(.002)
                first = time.perf_counter_ns() - start
                status = child.wait(timeout=20 + steps / 5)
                assert status == 0, folder
            finally:
                if child.poll() is None:
                    child.kill()
    rows = [json.loads(line) for line in log.read_bytes().splitlines()]
    assert len(rows) == steps + 1, folder
    for n, row in enumerate(rows):
        assert row["index"] == n and row["total"] == 10001 * (n // 2) + n % 2
        device, readback = row["gpu"]
        assert readback == 0 and row["ns"] >= row["presentNs"]
        if renderer == "gpu":
            assert isinstance(device, str) and device.strip()
        else:
            assert device is None
    return first


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--rounds", type=int, default=30)
    parser.add_argument("--steps", type=int, default=68)
    parser.add_argument("--renderer", choices=["software", "gpu"], default="software")
    parser.add_argument("--release", action="store_true")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--build-only", action="store_true")
    mode.add_argument("--prepared", action="store_true")
    args = parser.parse_args()
    assert args.rounds > 0 and 2 <= args.steps <= 100000
    root = args.out.resolve()
    if not args.prepared:
        root.mkdir(parents=True)
        prepare(args.cli.resolve(), root, args.release, args.renderer)
    jobs = frozen(args.cli.resolve(), root, args.release, args.renderer)
    if args.build_only:
        raise SystemExit(0)
    with (root / "observed.jsonl").open("x") as summary:
        for n in range(args.rounds):
            for folder, host in jobs:
                elapsed = launch(folder, host, n, args.steps, args.renderer)
                print(json.dumps(dict(case=folder.name, index=n, observedNs=elapsed)), file=summary, flush=True)
            jobs = jobs[1:] + jobs[:1]
            print("round", n + 1, flush=True)
