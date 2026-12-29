"""Fresh consumer. No changes to the source checkout or user Cargo configuration."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

os.environ.pop("RUVIS_PATH", None)
cli = Path(sys.argv[1]).resolve(strict=True)
renderer = Path(sys.argv[2]).resolve(strict=True)
source = """<script lang="rust">
#[derive(Default)]
struct State { name: String }
impl State { fn open(&mut self) { self.name = "Opened".into(); } }
</script>
<template><window><div role="button" tabindex="0" :aria-label="name" @click="open()"></div></window></template>
<style src="./local.css"></style>
"""


def check(*args, ok=True):
    proc = subprocess.run([cli, "check", "--manifest-path", manifest, "--json", *args],
                          cwd=app, capture_output=True)
    data = json.loads(proc.stdout)
    assert (proc.returncode == 0) == data["ok"] == ok, (args, data)
    print(args, data["ok"], [d["code"] for d in data.get("diagnostics", [])], flush=True)
    return data


with tempfile.TemporaryDirectory() as tmp:
    app = Path(tmp)
    manifest = app / "Cargo.toml"
    manifest.write_text("""[workspace]
members = ["unrelated"]
[package]
name="check-consumer"
version="0.1.0"
edition="2024"
[package.metadata.ruvue]
entry="src/App.rv"
[package.metadata.ruvue.runtime]
engine="native"
""")
    (app / "src").mkdir()
    (app / "src/main.rs").write_text("fn main() {}")
    other = app / "unrelated"
    (other / "src").mkdir(parents=True)
    (other / "Cargo.toml").write_text('[package]\nname="ruvue-view"\nversion="0.0.1"\nedition="2024"\n')
    (other / "src/lib.rs").write_text("")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=app, check=True)
    entry = app / "src/App.rv"
    css = app / "src/local.css"
    entry.write_text(source)
    css.write_text("div { border-bottom: 1px solid red; }")
    check("--fast", "--strict", ok=True)
    css.write_text("div { border-bottom: 1px dashed red; }")
    warning = check("--fast", "--strict", ok=False)["diagnostics"][0]
    assert warning["code"] == "RV9102" and warning["byte"] == 6
    css.write_text("div { width: 120px; height: 36px; }")
    probe = check("--ui")
    audit = probe["toolchain"]
    assert audit["host"] is None
    assert any(p["matchesCli"] is False for p in audit["applicationLock"]["packages"])
    failure = check("--mount", ok=False)
    assert "accessible name" in str(failure["diagnostics"]), failure
    entry.write_text(source.replace("</script>", 'fn init() -> State { State { name: "Open".into() } }\n</script>'))
    mismatch = check("--ui", "--expect-host", probe["hostFingerprint"], ok=False)
    assert mismatch["diagnostics"][0]["code"] == "RV9017"
    scenario = app / "scenario.json"
    scenario.write_text('[{"assertVisible":"Open"},{"click":"Open"},{"assertVisible":"Opened"}]')
    normal = check("--mount")
    assert normal["checkMode"] == "mount" and not normal["requiresVm"]
    # Both builds include SkParagraph. The flag still affects the host key.
    enabled = check("--mount", "--complex-scripts")
    for report in (normal, enabled):
        feature = report["toolchain"]["host"]["complexScripts"]
        if os.name == "nt":
            data = report["toolchain"]["host"]["icuData"]
            assert data["bytes"] > 0 and len(data["sha256"]) == 64
        assert feature["available"] is True and feature["enabled"] is True
    assert normal["hostCache"]["key"] != enabled["hostCache"]["key"]
    local = check("--scenario", scenario, "--ruvis-path", renderer)
    active = check("--scenario", scenario, "--ruvis-path", renderer, "--complex-scripts")
    for report in (local, active):
        assert report["checkMode"] == "scenario" and len(report["steps"]) == 3
        host = report["toolchain"]["host"]
        assert host["complexScripts"]["enabled"] is True
        assert host["complexScripts"]["available"] is True
        assert any(p["name"] == "ruvue_view" and p["matchesCli"] for p in host["packages"])
    assert local["hostCache"]["key"] != active["hostCache"]["key"]
