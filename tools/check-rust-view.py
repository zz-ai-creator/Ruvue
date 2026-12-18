"""Trace actual rustc units, final links, file hashes and behavior across edits."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
WRAPPER = r'''
use std::{env,fs::OpenOptions,io::Write,process::Command};
fn main() {
    let args:Vec<_>=env::args_os().skip(1).collect();
    if let Some(i)=args.iter().position(|a|a=="--crate-name") {
        let link=args.iter().any(|s|{
            let arg=s.to_string_lossy();
            arg.starts_with("--emit=") && arg[7..].split(',').any(|v|v=="link")
        });
        let probe=args.iter().any(|a|a.to_string_lossy().starts_with("--print"))
            && !args.iter().any(|a|a.to_string_lossy().starts_with("--emit"));
        let unit=args[i+1].to_string_lossy();
        let mut file=OpenOptions::new().create(true).append(true).open(env::var_os("TRACE_FILE").unwrap()).unwrap();
        file.write_all(format!("{unit} {link} {probe}\n").as_bytes()).unwrap();
    }
    let status=Command::new(&args[0]).args(&args[1..]).status().unwrap();
    std::process::exit(status.code().unwrap_or(1));
}
'''


def fingerprint(path):
    return [hashlib.sha256(path.read_bytes()).hexdigest(), path.stat().st_mtime_ns]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--cargo", action="store_true", help="Also exercise ruvue prepare and cargo build")
    args = parser.parse_args()
    cli = args.cli.resolve()
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="rust-view-", dir=target) as tmp:
        work = Path(tmp)
        rs = work / "trace.rs"
        wrapper = work / ("trace.exe" if os.name == "nt" else "trace")
        rs.write_text(WRAPPER, encoding="utf-8")
        subprocess.run(["rustc", "--edition=2024", rs, "-o", wrapper], check=True)
        log = work / "units.log"
        env = dict(os.environ, RUSTC_WRAPPER=str(wrapper), TRACE_FILE=str(log))
        entry = work / "Counter.ruvue"
        scenario = work / "steps.json"
        style = work / "counter.css"
        results = []

        def invoke(name, argv, check=True):
            log.write_bytes(b"")
            start = time.perf_counter()
            p = subprocess.run(argv, env=env, capture_output=True, encoding="utf-8")
            elapsed = (time.perf_counter() - start) * 1000
            assert (p.returncode == 0) == check, (name, p.stdout[-1500:], p.stderr[-800:])
            calls = [s.split() for s in log.read_text().splitlines()]
            units = [[unit, link] for unit, link, probe in calls if probe == "false"]
            record = {"edit": name, "commandMs": round(elapsed, 2), "units": units,
                      "targetProbes": len(calls) - len(units)}
            results.append(record)
            if argv[0] == cli:
                data = json.loads(p.stdout)
                record["rebuilt"] = data.get("rebuilt", [])
                if "executable" in data:
                    record["host"] = fingerprint(Path(data["executable"]))
                    record["cached"] = data["cached"]
                    record["steps"] = len(data["steps"])
                if not check:
                    record["error"] = data["diagnostics"][0]
            return record

        def run(name, template, script, label, number, size=14, error=None):
            entry.write_text(template + script + '<style scoped src="./counter.css"></style>', encoding="utf-8")
            style.write_text(".row { font-size: %dpx; }" % size, encoding="utf-8")
            scenario.write_text(json.dumps([
                {"assertVisible": label + " 0"},
                {"click": "Add"},
                {"assertStyle": {"label": label + " " + str(number), "fontSize": size}},
            ]), encoding="utf-8")
            row = invoke(name, [cli, "test", entry, "--scenario", scenario, "--engine", "native", "--json"], not error)
            if error:
                assert error in row["error"]["message"], row
            return row

        template = """<template><window width="240px" height="120px">
  <div>
    <text class="row">Count {{ state }}</text>
    <button @click="add">Add</button>
  </div>
</window></template>
"""
        module = """<script lang="rust">
type State = i32;
fn add(n: &mut State) { *n += 1; }
fn jump(n: &mut State) { *n += 3; }
fn doubled(n: &State) -> i32 { n * 2 }
</script>
"""
        base = run("warm", template, module, "Count", 1)
        template = template.replace("Count", "Total")
        run("literal", template, module, "Total", 1)
        template = template.replace('<text class="row">', '<div>\n<text class="row">').replace("</text>", "</text></div>")
        run("structure", template, module, "Total", 1)
        run("css", template, module, "Total", 1, 18)
        template = template.replace("state", "doubled")
        run("getter", template, module, "Total", 2, 18)
        template = template.replace('"add"', '"jump"')
        run("handler", template, module, "Total", 6, 18)
        template = template.replace("doubled", "state > 1 ? doubled + 1 : 0")
        run("expression", template, module, "Total", 7, 18)
        run("unknown field", template.replace("doubled", "missing"), module, "", 0, error="missing")
        run("unknown handler", template.replace('"jump"', '"missing"'), module, "", 0, error="missing")
        run("restore", template, module, "Total", 7, 18)
        assert all(not r["units"] and not r["rebuilt"] for r in results[1:]), results
        assert all(r["host"] == base["host"] and r["cached"] for r in results[1:] if "host" in r)
        body = module.replace("+= 3", "+= 4")
        run("body", template, body, "Total", 9, 18)
        api = body.replace("fn jump", "fn leap")
        template = template.replace('"jump"', '"leap"')
        run("contract", template, api, "Total", 9, 18)
        for row in results[-2:]:
            assert len(row["units"]) == 1 and row["units"][0][1] == "true" and len(row["rebuilt"]) == 1, row
        row = run("rustc", template, api.replace("n * 2", "n * unknown"), "", 0, error="unknown")
        assert row["error"]["code"] == "RV9002"
        assert row["error"]["byte"] == entry.read_bytes().index(b"unknown"), row
        if args.cargo:
            app = work / "app"
            src = ROOT / "examples/rust-app"
            shutil.copytree(src / "src", app / "src")
            shutil.copy(src / "Cargo.lock", app)
            manifest = app / "Cargo.toml"
            manifest.write_text((src / "Cargo.toml").read_text().replace("../../crates", (ROOT / "crates").as_posix()))
            # An unrelated Cargo project can have the same package and binary
            # names. Never publish this temporary app into its target directory.
            cargo_target = work / "cargo"
            for name in ("warm", "template", "css", "body"):
                file = app / "src" / {"css": "counter.css", "body": "counter.rs"}.get(name, "Counter.ruvue")
                if name != "warm":
                    code = file.read_text().replace("Count {{", "Total {{").replace("8px;", "4px;").replace("add(1)", "add(2)")
                    assert code != file.read_text()
                    file.write_text(code)
                prep = invoke("prepare " + name, [cli, "prepare", "--manifest-path", manifest, "--json"])
                assert not prep["units"], prep
                row = invoke("cargo " + name, ["cargo", "build", "--manifest-path", manifest, "--locked", "--target-dir", cargo_target])
                binary = cargo_target / "debug" / ("rust-counter.exe" if os.name == "nt" else "rust-counter")
                row["host"] = fingerprint(binary)
                row["source"] = fingerprint(app / "target/ruvue/app.rs")
                row["view"] = fingerprint(app / "target/ruvue/app.rvui")
                if name == "warm":
                    initial = row
                elif name == "body":
                    assert row["units"] == [["rust_counter", "true"]], row
                else:
                    assert not row["units"] and row["source"] == initial["source"] and row["view"] != initial["view"], row
                    assert row["host"] == initial["host"], row
        print(json.dumps(results, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
