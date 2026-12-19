"""Run prepared Cargo apps with both VM engines and both component directions."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "apps/cli/tests/fixtures/rust/mixed"


def fingerprint(path):
    return sha256(path.read_bytes()).hexdigest(), path.stat().st_mtime_ns


def run(folder, tag, args, success=True, **env):
    p = subprocess.run(args, cwd=folder, capture_output=True, timeout=1200,
                       env=dict(os.environ, **env))
    (folder / (tag + ".out")).write_bytes(p.stdout)
    (folder / (tag + ".err")).write_bytes(p.stderr)
    if (p.returncode == 0) != success:
        raise RuntimeError(tag, p.stdout[-500:], p.stderr[-1500:])
    return p


def fixture(cli, root, engine, suite):
    package = f"prepared-{suite}-{engine}"
    folder = root / package
    src = folder / "src"
    shutil.copytree(FIXTURES / suite, src)
    (src / "main.rs").write_text("ruvue::prepared!();\nfn main() { run(); }\n")
    (folder / "Cargo.toml").write_text(f"""[workspace]
[package]
name = "{package}"
version = "0.1.0"
edition = "2024"
[package.metadata.ruvue]
entry = "src/App.rv"
[package.metadata.ruvue.runtime]
engine = "{engine}"
[dependencies]
ruvue = {{ path = "{(ROOT/'crates/ruvue').as_posix()}", default-features = false, features = ["{engine}"] }}
""")
    command = [cli, "prepare", "--json"]
    negative = run(folder, "native", command + ["--engine", "native"], False)
    assert json.loads(negative.stdout)["diagnostics"][0]["code"] == "RV9003"
    assert not (folder / "target/ruvue/app.rs").exists()
    entry = src / "App.rv"
    original = entry.read_text()
    if suite == "reverse":
        original = original.replace('<Counter label="Second"/>', '')
    original = original.replace("<div>", '<div class="box">', 1)
    if suite == "sync":
        original = original.replace("<Group/>", '<div class="box"><Group/></div>')
    original += '\n<style scoped>.box { padding: 4px; }</style>\n'
    template = original.replace('v-if="visible"', 'v-if="!visible"').replace(
        '<Group/>', '<text>Prepared</text><Group/>')
    assert template != original
    baseline = None
    for tag, text in (("warm", original), ("template", template),
                      ("css", template.replace("4px;", "8px;")), ("restore", original)):
        entry.write_text(text)
        data = json.loads(run(folder, tag, command).stdout)
        assert data["ok"] and data["engine"] == engine and data["requiresVm"]
        assert data["behavior"] == "mixed" and data["vmSources"]
        source = fingerprint(Path(data["source"]))
        view = fingerprint(Path(data["view"]))[0]
        cmd = ["cargo", "build", "--message-format=json"]
        if baseline:
            cmd.append("--locked")
        result = run(folder, tag + "-build", cmd)
        messages = [json.loads(line) for line in result.stdout.splitlines()]
        artifacts = [m for m in messages if m["reason"] == "compiler-artifact"]
        engines = {m["target"]["name"] for m in artifacts} & {"ruvue_quickjs", "ruvue_v8"}
        assert engines == {"ruvue_" + engine}, engines
        [binary] = [Path(m["executable"]) for m in artifacts
                    if m.get("executable") and m["target"]["name"] == package]
        current = source, fingerprint(binary)
        if baseline:
            assert current == baseline and all(m["fresh"] for m in artifacts), tag
            assert view != previous and (view == first) == (tag == "restore")
        else:
            baseline, first = current, view
        previous = view
        process = run(folder, tag + "-window", [binary, "--smoke"], RUVUE_VM_AUDIT="1")
        events = [line for line in process.stderr.decode().splitlines() if line.startswith("ruvue-vm ")]
        hidden = suite == "reverse" and tag in ("template", "css")
        expected = ["ruvue-vm mount 0", "ruvue-vm unmount 0"] if hidden else [
            "ruvue-vm create", "ruvue-vm mount 1", "ruvue-vm unmount 1"]
        assert events == expected, events
        print(package, tag, events, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    for vm in ("quickjs", "v8"):
        for name in ("reverse", "sync"):
            fixture(args.cli.resolve(), args.output.resolve(), vm, name)
