"""Compare legacy script, mixed and Rust counter processes on identical inputs."""
import argparse
from hashlib import sha256
import json
import os
import shutil
from pathlib import Path
from statistics import median
import subprocess
from time import perf_counter_ns

VIEW = """<template><window width="320px" height="180px"><div>
<Caption/>
<text>Total {{ count }} double {{ result }}</text>
<button @click="once()">One</button>
<button @click="many()">Many</button>
</div></window></template>
"""
RUST = """<script lang="rust">
use crate::views::Caption;
#[derive(Default)]
struct State { count: i32, result: i32 }
impl State {
    fn doubled(&self) -> i32 { self.count * 2 }
    fn once(&mut self) { self.count += 1; self.result = self.doubled(); }
    fn many(&mut self) { for _ in 0..10000 { self.count += 1; } self.result = self.doubled(); }
}
</script>"""
SCRIPT = """<script setup lang="LANG">
import Caption from "./Caption.rv"
const count = ref(0)
const result = ref(0)
function doubled() { return count.value * 2 }
function once() { count.value++; result.value = doubled() }
function many() {
    for (let i = 0; i < 10000; i++) count.value++
    result.value = doubled()
}
</script>"""
CAPTION = "<template><text>Counter</text></template>"
STEPS = [{"assertVisible": "Counter"}, {"assertVisible": "Total 0 double 0"}]
for i in range(3):
    for label, delta in (("One", 1), ("Many", 10001)):
        total = 10001 * i + delta
        STEPS.extend([{"click": label}, {"assertVisible": f"Total {total} double {total*2}"}])


def run(folder, tag, command, env, payload=None):
    start = perf_counter_ns()
    p = subprocess.run(command, cwd=folder, env=env, input=payload, capture_output=True, timeout=600)
    ms = (perf_counter_ns() - start) / 1e6
    (folder / (tag + ".log")).write_bytes(p.stderr)
    (folder / (tag + ".json")).write_bytes(p.stdout)
    if p.returncode:
        raise RuntimeError((folder.name, tag, p.stderr[-500:], p.stdout[-500:]))
    return json.loads(p.stdout), ms


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--rounds", type=int, default=30)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("expected positive rounds")
    out, cli = args.output.resolve(), args.cli.resolve()
    out.mkdir(parents=True)
    env = dict(os.environ, RUVUE_DEV_HOST="off")
    for key in ("RUVUE_VIEW_STDIN", "RUVUE_VIEW_WATCH", "RUVUE_OUTPUT_DIR"):
        env.pop(key, None)
    configs = [("rust", "native", "native")]
    configs.extend((lang, path, engine) for lang in ("js", "ts")
                   for path in ("legacy", "mixed") for engine in ("quickjs", "v8"))
    jobs, results = [], {}
    cli_hash = sha256(cli.read_bytes()).hexdigest()
    for lang, path, engine in configs:
        name = f"{lang}-{path}-{engine}"
        folder = out / name
        folder.mkdir()
        (folder / "App.rv").write_text(VIEW + (RUST if lang == "rust" else SCRIPT.replace("LANG", lang)))
        child = CAPTION if path == "legacy" else CAPTION + '\n<script lang="rust">type State = i32;</script>'
        (folder / "Caption.rv").write_text(child)
        (folder / "steps.json").write_text(json.dumps(STEPS))
        flags = ["App.rv", "--json", "--engine", engine]
        data, _ = run(folder, "prepare", [cli, "test", *flags, "--scenario", "steps.json"], env)
        assert data["engine"] == engine and data["execution"] == ("compiled" if path == "legacy" else "rust-view")
        host = Path(data["executable"])
        binary = folder / host.name
        shutil.copy2(host, binary)
        context, _ = run(folder, "context", [cli, "context", *flags], env)
        assert context["requiresVm"] == (engine != "native")
        assert data["ok"] and len(data["steps"]) == len(STEPS)
        payload = None
        child_env = env.copy()
        if path != "legacy":
            wire = run(folder, "emit", [cli, "emit", *flags], env)[0]["view"]
            wire["mode"] = "inspect"
            payload = json.dumps(wire).encode()
            child_env["RUVUE_VIEW_STDIN"] = "1"
        request = dict(command="test", scenario=str(folder / "steps.json"), theme="light", scale=1)
        jobs.append((folder, [binary, json.dumps(request)], child_env, payload))
        results[name] = dict(cli=cli_hash, binary=sha256(binary.read_bytes()).hexdigest(), bytes=binary.stat().st_size,
                             view=sha256(payload).hexdigest() if payload else None,
                             scenario=sha256((folder / "steps.json").read_bytes()).hexdigest(),
                             wireBytes=len(payload or b""), ms=[])
        print(name, "prepared", flush=True)
    reference = None
    for i in range(args.rounds):
        shift = i % len(jobs)
        for folder, command, child_env, payload in jobs[shift:] + jobs[:shift]:
            result, ms = run(folder, f"round-{i}", command, child_env, payload)
            steps = result["steps"]
            assert [s["action"] for s in steps] == [next(iter(s)) for s in STEPS]
            assert all(s["ok"] for s in steps)
            trace = (steps, result.get("events", []))
            if reference is None:
                reference = trace
            assert trace == reference, (folder.name, i)
            results[folder.name]["ms"].append(ms)
        (out / "results.json").write_text(json.dumps(results, indent=2))
    for name, row in results.items():
        print(name, round(median(row["ms"]), 2), "ms", len(row["ms"]), "processes")


if __name__ == "__main__":
    main()
