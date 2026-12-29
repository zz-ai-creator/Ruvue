"""Audit a complete interleaved native window run. Retain outliers and hash every input."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy
from statistics import median


def require(condition, where):
    if not condition:
        raise ValueError(where)


def stats(ns):
    samples = sorted(ns)
    n = len(samples)
    result = {"count": n, "medianMs": median(samples) / 1e6, "maxMs": samples[-1] / 1e6}
    if n >= 1000:
        for p in (95, 99):
            result[f"p{p}Ms"] = samples[(n*p+99)//100-1] / 1e6
        result["over16_67ms"] = sum(t > 16_670_000 for t in samples)
    return result


def audit(root):
    manifest = json.loads((root / "hosts.json").read_bytes())
    backend = manifest["requestedRenderer"]
    require(backend in ("software", "gpu"), "unknown renderer")
    hosts = manifest["hosts"]
    cases = ["rust-native-native"] + [
        f"{lang}-{path}-{engine}" for lang in ("js", "ts")
        for path in ("legacy", "mixed") for engine in ("quickjs", "v8")]
    require(list(hosts) == cases, "configuration mismatch")
    fixture = runpy.run_path(str(Path(__file__).with_name("check-counter-paths.py")))
    schedule = (root / "observed.jsonl").read_bytes()
    observed = [json.loads(line) for line in schedule.splitlines()]
    require(len(observed) == 270, "expected 30 rounds of 9 starts")
    gpu = set()
    results = {}
    fingerprints = {}
    for row in observed:
        case = row["case"]
        n = row["index"]
        i = len(fingerprints)
        require(n == i // 9 and case == cases[(i+n) % 9], f"wrong schedule at {i}")
        folder = root / case
        if n == 0:
            build = json.loads((folder / "build.json").read_bytes())
            require(build["hostCache"]["profile"] == ("release" if manifest["release"] else "dev"), case)
            require(build["ok"] and build["desktopProbe"] and build["requestedRenderer"] == backend
                    and build["engine"] == case.split("-")[-1], case)
            lang, path, _ = case.split("-")
            expected = fixture["RUST"] if lang == "rust" else fixture["SCRIPT"].replace("LANG", lang)
            require((folder/"App.rv").read_text() == fixture["VIEW"] + expected, case)
            child = fixture["CAPTION"]
            if path != "legacy":
                child += '\n<script lang="rust">type State = i32;</script>'
            require((folder/"Caption.rv").read_text() == child, case)
            if path == "legacy":
                # Historical compiled-host JSON omitted requiresVm. The engine
                # and execution fields above and below identify this path.
                require(build["execution"] == "compiled" and build.get("requiresVm", True) is True, case)
            else:
                require(build["requiresVm"] == (lang != "rust") and build["execution"] == "rust-view", case)
            files = dict(binary=Path(build["executable"]), app=folder/"App.rv", caption=folder/"Caption.rv")
            if "legacy" not in case:
                files["view"] = Path(build["view"])
            for key, file in files.items():
                require(folder in file.parents and sha256(file.read_bytes()).hexdigest() == hosts[case][key], file)
            results[case] = {k: [] for k in ("external", "start", "one", "many", "onePresent", "manyPresent")}
        group = results[case]
        log = folder / f"{n}.jsonl"
        data = log.read_bytes()
        fingerprints[f"{case}/{n}"] = sha256(data).hexdigest()
        frames = [json.loads(line) for line in data.splitlines()]
        require(len(frames) == 69 and row["observedNs"] >= frames[0]["ns"], log)
        group["external"].append(row["observedNs"])
        for j, frame in enumerate(frames):
            renderer, readback = frame["gpu"]
            if backend == "gpu":
                require(isinstance(renderer, str) and renderer.strip(), log)
            else:
                require(renderer is None, log)
            require(readback == 0 and frame["index"] == j
                    and frame["total"] == 10001*(j//2) + j%2
                    and frame["ns"] >= frame["presentNs"] >= 0, (log, j))
            gpu.add(renderer or "software")
            label = "start" if not j else "one" if j % 2 else "many"
            group[label].append(frame["ns"])
            if j:
                group[label+"Present"].append(frame["presentNs"])
    require(len(gpu) == 1, gpu)
    return dict(manifest, renderer=gpu.pop(), scheduleHash=sha256(schedule).hexdigest(), logHashes=fingerprints,
                metrics={case: {key: stats(v) for key, v in group.items()}
                         for case, group in results.items()})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    result = audit(args.root.resolve())
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    for name, row in result["metrics"].items():
        print(name, round(row["external"]["medianMs"], 2),
              *(round(row[k][p], 3) for k in ("one", "many") for p in ("medianMs", "p95Ms", "p99Ms")))
