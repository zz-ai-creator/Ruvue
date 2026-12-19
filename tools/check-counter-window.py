"""Measure matched button requests through presentation on real GLES windows."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import time

source = runpy.run_path(str(Path(__file__).with_name("check-counter-paths.py")))


def prepare(cli, root, release):
    cases = [("rust", "native", "native")]
    cases.extend((lang, path, engine) for lang in ("js", "ts")
                 for path in ("legacy", "mixed") for engine in ("quickjs", "v8"))
    hosts = []
    manifest = {}
    for lang, path, engine in cases:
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
        cmd = [cli, "build", "App.rv", "--json", "--renderer", "gles", "--engine", engine]
        if release:
            cmd.append("--release")
        data, _ = source["run"](folder, "build", cmd, env)
        assert data["desktopProbe"] and data["engine"] == engine
        assert data["execution"] == ("compiled" if path == "legacy" else "rust-view")
        host = Path(data["executable"])
        assert folder in host.parents
        def digest(file):
            return sha256(file.read_bytes()).hexdigest()
        manifest[folder.name] = dict(binary=digest(host), bytes=host.stat().st_size,
                                     view=digest(Path(data["view"])) if path != "legacy" else None,
                                     app=digest(folder / "App.rv"), caption=digest(folder / "Caption.rv"))
        print(folder.name, manifest[folder.name]["binary"], flush=True)
        hosts.append((folder, host))
    (root / "hosts.json").write_text(json.dumps(dict(cli=digest(cli), release=release, hosts=manifest), indent=2))
    return hosts


def launch(folder, host, index, steps):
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
        assert row["gpu"][0] and row["gpu"][1] == 0 and row["ns"] >= row["presentNs"]
    return first


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--rounds", type=int, default=30)
    parser.add_argument("--steps", type=int, default=68)
    parser.add_argument("--release", action="store_true")
    args = parser.parse_args()
    assert args.rounds > 0 and 2 <= args.steps <= 100000
    root = args.out.resolve()
    root.mkdir(parents=True)
    jobs = prepare(args.cli.resolve(), root, args.release)
    with (root / "observed.jsonl").open("x") as summary:
        for n in range(args.rounds):
            for folder, host in jobs:
                elapsed = launch(folder, host, n, args.steps)
                print(json.dumps(dict(case=folder.name, index=n, observedNs=elapsed)), file=summary, flush=True)
            jobs = jobs[1:] + jobs[:1]
            print("round", n + 1, flush=True)
