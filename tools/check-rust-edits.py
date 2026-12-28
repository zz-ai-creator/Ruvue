"""Measure independent check, compile, final link and first confirmed input after edits."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from time import perf_counter


ROOT = Path(__file__).resolve().parents[1]
PROBE = r"""
use std::{env,fs::OpenOptions,io::Write,process::Command,time::Instant};
fn main() {
    let mut args = env::args_os().skip(1).collect::<Vec<_>>();
    let linker = env::current_exe().unwrap().file_stem().unwrap() == "measure-link";
    let (program, unit) = if linker {
        (env::var_os("REAL_LINKER").unwrap(), "final-link".to_string())
    } else {
        let program = args.remove(0);
        let unit = args.windows(2).find(|w| w[0]=="--crate-name")
            .map(|w| w[1].to_string_lossy().to_string()).unwrap_or_default();
        if unit.starts_with("ruvue_") && unit.len()==38 && args.iter().any(|v| {
            let v = v.to_string_lossy();
            v.starts_with("--emit=") && v.split(['=',',']).any(|s|s=="link")
        }) {
            args.push("-C".into());
            args.push(format!("linker={}", env::var("LINK_PROBE").unwrap()).into());
        }
        (program,unit)
    };
    let start=Instant::now();
    let status=Command::new(program).args(&args).status().unwrap();
    let elapsed=start.elapsed().as_micros();
    if linker || args.iter().any(|v| v.to_string_lossy().starts_with("--emit=")) {
        let mut log=OpenOptions::new().append(true).create(true)
            .open(env::var_os("UNIT_LOG").unwrap()).unwrap();
        log.write_all(format!("{unit} {elapsed}\n").as_bytes()).unwrap();
    }
    std::process::exit(status.code().unwrap_or(1));
}
"""


def write(file, content):
    file.parent.mkdir(exist_ok=True, parents=True)
    file.write_text(content, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    cli, out = args.cli.resolve(), args.output.resolve()
    out.mkdir(parents=True)
    app, kit = out / "app", out / "kit"
    write(out / "Cargo.toml", '[workspace]\nmembers=["app","kit","math"]\nresolver="3"')
    write(out / "math/Cargo.toml", '[package]\nname="edit-math"\nversion="0.1.0"\nedition="2024"')
    dependency = out / "math/src/lib.rs"
    write(dependency, "pub fn delta()->i32 { 1 }")
    write(kit / "Cargo.toml", f"""[package]
name="edit-kit"
version="0.1.0"
edition="2024"
[dependencies]
edit-math={{path="../math"}}
ruvue-runtime={{path="{(ROOT / 'crates/ruvue-runtime').as_posix()}"}}
[package.metadata.ruvue.components]
Counter="src/Counter.rv"
""")
    library = kit / "src/lib.rs"
    write(library, 'use edit_math::delta;\ninclude!("../ruvue-generated/views.rs");')
    widget = kit / "src/Counter.rv"
    write(widget, """<template><div>
<text class="counter">Count {{ state }}</text>
<button @click="add()">Add</button>
</div></template>
<script lang="rust">
type State = i32;
fn add(value:&mut State) { *value += crate::delta(); }
fn jump(value:&mut State, previous:i32) { *value = previous + crate::delta() + 1; }
</script>
<style scoped>.counter { font-size: 14px; }</style>""")
    write(app / "Cargo.toml", """[package]
name="consumer"
version="0.1.0"
edition="2024"
[dependencies]
edit-kit={path="../kit"}
[package.metadata.ruvue]
entry="src/App.rv"
scenario="test.json"
""")
    write(app / "src/main.rs", "fn main() {}")
    write(app / "src/App.rv", """<template><window width="280px" height="160px"><Counter/></window></template>
<script lang="rust">
use edit_kit::views::Counter;
#[derive(Default)]
struct State {}
</script>""")
    suffix = ".exe" if os.name == "nt" else ""
    wrapper = out / ("probe" + suffix)
    link = out / ("measure-link" + suffix)
    write(out / "probe.rs", PROBE)
    cmd = subprocess.check_output(["rustc", "--edition=2024", "probe.rs", "--print", "link-args"],
                                  cwd=out, encoding="utf-8")
    linker = json.JSONDecoder().raw_decode(cmd[cmd.find('"'):])[0]
    link.write_bytes(wrapper.read_bytes())
    link.chmod(0o755)
    log = out / "units.log"
    env = dict(os.environ, RUSTC_WRAPPER=str(wrapper), LINK_PROBE=str(link),
               REAL_LINKER=linker, UNIT_LOG=str(log))
    report = []

    def execute(name, command, cwd):
        log.write_bytes(b"")
        start = perf_counter()
        result = subprocess.run([cli, command, "--json"], cwd=cwd, env=env, capture_output=True, timeout=600)
        elapsed = (perf_counter() - start) * 1000
        base = out / f"{name}-{command}"
        base.with_suffix(".json").write_bytes(result.stdout)
        base.with_suffix(".log").write_bytes(result.stderr)
        assert not result.returncode, (name, command, result.stdout[-800:], result.stderr[-600:])
        data = json.loads(result.stdout)
        assert data["ok"]
        units = [[u, int(us) / 1000] for u, us in (s.split() for s in log.read_text().splitlines())]
        return data, {"elapsedMs": round(elapsed, 3), "unitsMs": units}

    for name, path, old, new, label, value, size in [
        ("warm", widget, "", "", "Count", 1, 14),
        ("css", widget, "14px", "18px", "Count", 1, 18),
        ("literal", widget, "Count {{", "Total {{", "Total", 1, 18),
        ("binding", widget, 'click="add()"', 'click="jump(state)"', "Total", 2, 18),
        ("function", widget, "delta() + 1", "delta() + 2", "Total", 3, 18),
        ("dependency", dependency, "{ 1 }", "{ 4 }", "Total", 6, 18),
    ]:
        write(app / "test.json", json.dumps([{"click":"Add"},
              {"assertStyle":{"label":f"{label} {value}", "fontSize":size}}]))
        if old:
            text = path.read_text()
            assert text.count(old) == 1
            write(path, text.replace(old, new))
        start = perf_counter()
        _, prep = execute(name, "prepare", kit)
        _, check = execute(name, "check", app)
        data, test = execute(name, "test", app)
        elapsed = (perf_counter() - start) * 1000
        assert len(data["steps"]) == 2 and all(s["ok"] for s in data["steps"])
        row = dict(edit=name, prepare=prep, check=check, test=test, confirmedMs=round(elapsed, 3),
                   rebuilt=data["rebuilt"], cached=data["cached"])
        report.append(row)
        write(out / "results.json", json.dumps(report, indent=2))
        print(name, row["confirmedMs"], test["unitsMs"][-4:], flush=True)
        assert not prep["unitsMs"]
        assert all(unit != "final-link" for unit, _ in check["unitsMs"])
        if name in ("literal", "css", "binding"):
            assert not check["unitsMs"] and not test["unitsMs"] and data["cached"] and not data["rebuilt"]
        elif name != "warm":
            for phase in (check, test):
                expected = ["edit_kit", "host"] + (["final-link"] if phase is test else [])
                if name == "dependency":
                    expected.append("edit_math")
                assert sorted("host" if unit.startswith("ruvue_") and len(unit) == 38 else unit
                              for unit, _ in phase["unitsMs"]) == sorted(expected), phase


if __name__ == "__main__":
    main()
