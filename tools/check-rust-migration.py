"""Exercise engine migration, script fallback and paired native artifact recovery."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess


TEMPLATE = """<template><window width="240px" height="120px">
<div><text>Count {{ state }}</text><button @click="add()">Add</button></div>
</window></template>
<style scoped>button { width: 80px; height: 32px; }</style>
"""
SCRIPT = """<script setup lang="LANG">
const state = ref(0)
function add() { state.value += 1 }
</script>
"""
NATIVE = """<script lang="rust">
type State = i32;
fn add(n: &mut State) { *n += 1; }
</script>
"""


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cache", type=Path, help="Reuse a dedicated drill cache across runs")
    args = parser.parse_args()
    cli, out = args.cli.resolve(), args.output.resolve()
    out.mkdir(parents=True)
    entry = out / "App.rv"
    plan = out / "steps.json"
    env = os.environ.copy()
    env.pop("RUVUE_OUTPUT_DIR", None)
    env["RUVUE_CACHE_DIR"] = str(args.cache.resolve() if args.cache else out / "cache")
    observations = {}
    hosts = {}
    evidence = []

    def call(tag, *cmd, reject=None):
        p = subprocess.run(cmd, cwd=out, env=env, capture_output=True, timeout=600)
        (out / (tag + ".log")).write_bytes(p.stderr)
        (out / (tag + ".json")).write_bytes(p.stdout)
        if reject:
            assert p.returncode and reject in (p.stdout + p.stderr).decode(), tag
            return
        assert p.returncode == 0, (tag, p.stderr[-500:], p.stdout[-500:])
        if cmd[0] == cli:
            result = json.loads(p.stdout)
            assert result["ok"] and not result.get("diagnostics"), tag
            return result

    def run(tag, engine, mode, step=1):
        print(tag, flush=True)
        env["RUVUE_DEV_HOST"] = mode
        flags = ["--engine", engine, "--json"]
        native = engine == "native"
        ctx = call(tag + "-context", cli, "context", entry, *flags)
        assert ctx["requiresVm"] == (not native) and ctx["engine"] == engine
        assert ctx["behavior"] == ("rust" if native else "script")
        assert bool(ctx["vmSources"]) == (not native)
        if not native:
            assert any(Path(s).name == entry.name for s in ctx["vmSources"])
            call(tag + "-reject", cli, "context", entry, "--engine", "native", "--json",
                 reject="requires quickjs or v8")
        for theme in ("light", "dark"):
            for scale in ("1", "2"):
                key = f"{tag}-{theme}-{scale}"
                image = out / (key + ".png")
                steps = [{"assertVisible": "Count 0"}, {"click": "Add"},
                         {"assertVisible": f"Count {step}"}, {"screenshot": str(image)}]
                plan.write_text(json.dumps(steps), encoding="utf-8")
                data = call(key, cli, "test", entry, "--scenario", plan, *flags,
                            "--theme", theme, "--scale", scale)
                expected = "rust-view" if native else ("compiled" if mode == "off" else "shared")
                assert data["execution"] == expected and data["engine"] == engine, key
                assert len(data["steps"]) == len(steps) and all(s["ok"] for s in data["steps"])
                cache = data["hostCache"]
                lane = (engine, expected)
                assert cache["engine"] == engine
                assert hosts.setdefault(cache["key"], lane) == lane
                result = (digest(image), data["steps"][:-1], data.get("events"))
                assert observations.setdefault((theme, scale, step), result) == result, key
                evidence.append([key, digest(entry), cache["key"], digest(image)])

    def freeze(tag):
        build = call(tag, cli, "build", entry, "--engine", "native", "--json")
        root = Path(build["executable"]).parent
        folder = out / tag
        folder.mkdir()
        files = [Path(build["executable"]), Path(build["view"]), root / "Cargo.lock",
                 root / "Cargo.toml", entry, *root.glob("LICENSE-*.txt")]
        for source in files:
            shutil.copy2(source, folder)
        hashes = {file.name: digest(file) for file in folder.iterdir()}
        (out / (tag + "-hashes.json")).write_text(json.dumps(hashes, indent=2))
        return folder, hashes, files[0].name, files[1].name

    def launch(tag, bundle):
        folder, hashes, exe, _ = bundle
        assert {file.name: digest(file) for file in folder.iterdir()} == hashes
        call(tag, folder / exe, "--smoke")

    for lang in ("ts", "js"):
        entry.write_text(TEMPLATE + SCRIPT.replace("LANG", lang), encoding="utf-8")
        original = entry.read_bytes()
        for vm in ("quickjs", "v8"):
            run(lang + "-" + vm, vm, "auto")
        entry.write_text(TEMPLATE + NATIVE, encoding="utf-8")
        run(lang + "-native", "native", "auto")
        entry.write_bytes(original)
        for vm in ("quickjs", "v8"):
            run(lang + "-rollback-" + vm, vm, "off")
            run(lang + "-resume-" + vm, vm, "auto")
        assert entry.read_bytes() == original

    entry.write_text(TEMPLATE + NATIVE, encoding="utf-8")
    first = freeze("version1")
    launch("start1", first)
    entry.write_text((TEMPLATE + NATIVE).replace("add", "advance").replace("+= 1", "+= 2"))
    run("upgrade", "native", "auto", 2)
    second = freeze("version2")
    launch("start2", second)
    mismatch = out / "mismatch"
    shutil.copytree(first[0], mismatch)
    shutil.copy2(second[0] / second[3], mismatch / first[3])
    call("mismatched-view", mismatch / first[2], "--smoke",
         reject="Incompatible development IR behavior contract")
    entry.write_text(TEMPLATE + NATIVE.replace("+= 1", "+= missing"))
    call("broken", cli, "build", entry, "--engine", "native", "--json", reject="missing")
    restored = out / "restored"
    shutil.copytree(first[0], restored)
    entry.write_bytes((restored / entry.name).read_bytes())
    launch("restart1", (restored, *first[1:]))
    run("recovered", "native", "auto")
    (out / "report.json").write_text(json.dumps(evidence, indent=2))
    print(len(evidence), "scenario runs,", len(hosts), "host keys, rollback passed")


if __name__ == "__main__":
    main()
