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
        entry = work / "Counter.rv"
        scenario = work / "steps.json"
        style = work / "counter.css"
        results = []

        def invoke(name, argv, check=True):
            log.write_bytes(b"")
            start = time.perf_counter()
            p = subprocess.run(argv, env=env, capture_output=True, encoding="utf-8")
            elapsed = (time.perf_counter() - start) * 1000
            if (p.returncode == 0) != check:
                first = p.stderr.find("error[")
                detail = p.stderr[first:first + 1500] if first >= 0 else p.stderr[-1500:]
                raise AssertionError((name, p.stdout[:1500], detail))
            calls = [s.split() for s in log.read_text().splitlines()]
            units = [[unit, link] for unit, link, probe in calls if probe == "false"]
            record = {"edit": name, "commandMs": round(elapsed, 2), "units": units,
                      "targetProbes": len(calls) - len(units)}
            results.append(record)
            if argv[0] == cli:
                data = json.loads(p.stdout)
                record["rebuilt"] = data.get("rebuilt", [])
                if "executable" in data:
                    assert data["requiresVm"] is False, name
                    record["host"] = fingerprint(Path(data["executable"]))
                    record["cached"] = data["cached"]
                    record["cache"] = data["hostCache"]
                    assert record["cache"]["engine"] == "native"
                    if record["cached"]:
                        assert record["cache"]["cargoFresh"] and not record["cache"]["changes"], record
                    record["steps"] = len(data.get("steps", []))
                if name == "external CSS recovery":
                    assert "skipped declaration" in p.stderr and "invalid-template-property" in p.stderr, p.stderr
                    assert "counter.css" in p.stderr, p.stderr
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
    <button @click="add()">Add</button>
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
        template = template.replace('"add()"', '"jump()"')
        run("handler", template, module, "Total", 6, 18)
        template = template.replace("doubled", "state > 1 ? doubled + 1 : 0")
        run("expression", template, module, "Total", 7, 18)
        run("unknown field", template.replace("doubled", "missing"), module, "", 0, error="missing")
        run("unknown handler", template.replace('"jump()"', '"missing()"'), module, "", 0, error="missing")
        # Restore a valid scenario after the missing-handler probe. Direct style src
        # recovers with a diagnostic. The same declaration in an import is strict.
        run("valid before invalid CSS", template, module, "Total", 7, 18)
        style.write_text(".row { invalid-template-property: 18px; font-size: 18px; }", encoding="utf-8")
        invoke("external CSS recovery", [cli, "test", entry, "--scenario", scenario,
                                         "--engine", "native", "--json"])
        entry.write_text(template + module + '<style scoped>@import "./counter.css";</style>', encoding="utf-8")
        style.write_text(".row { invalid-template-property: 18px; }", encoding="utf-8")
        bad_css = invoke("invalid CSS", [cli, "test", entry, "--scenario", scenario,
                                        "--engine", "native", "--json"], False)
        assert "invalid-template-property" in bad_css["error"]["message"], bad_css
        run("restore", template, module, "Total", 7, 18)
        assert all(not r["units"] and not r["rebuilt"] for r in results[1:]), results
        assert all(r["host"] == base["host"] and r["cached"] for r in results[1:] if "host" in r)
        body = module.replace("+= 3", "+= 4")
        run("body", template, body, "Total", 9, 18)
        api = body.replace("fn jump", "fn leap")
        template = template.replace('"jump()"', '"leap()"')
        run("contract", template, api, "Total", 9, 18)
        for row in results[-2:]:
            assert len(row["units"]) == 1 and row["units"][0][1] == "true" and len(row["rebuilt"]) == 1, row
        row = run("rustc", template, api.replace("n * 2", "n * unknown"), "", 0, error="unknown")
        assert row["error"]["code"] == "RV9002"
        assert row["error"]["byte"] == entry.read_bytes().index(b"unknown"), row
        tasks = work / "tasks"
        shutil.copytree(ROOT / "examples/rust-tasks", tasks)
        child = tasks / "Entry.rv"
        parent = tasks / "App.rv"
        steps = tasks / "test.json"
        test = [cli, "test", parent, "--scenario", steps, "--engine", "native", "--json"]
        first = invoke("component warm", test)
        assert first["steps"] == 21
        child.write_text(child.read_text().replace("gap: 6px", "gap: 7px").replace(">Add<", ">Create<"))
        steps.write_text(steps.read_text().replace('"Add"', '"Create"'))
        simple = parent.read_text()
        original = steps.read_text()
        for change in ("child template and css", "list reads draft", "remove list dependency",
                       "nested template", "new component site"):
            if change == "list reads draft":
                parent.write_text(simple.replace("{{ index + 1 }}. {{ task.title }}",
                                                 "{{ index + 1 }}. {{ task.title }}{{ draft }}"))
                edit = json.loads(original)
                edit.insert(edit.index({"type": "Bravo"}) + 1, {"assertVisible": "1. AlphaBravo"})
                steps.write_text(json.dumps(edit))
            if change == "remove list dependency":
                parent.write_text(simple)
                steps.write_text(original)
            if change == "nested template":
                fragment = ('<template v-for="peer in tasks" :key="peer.id">'
                            '<text v-if="peer.id !== task.id">{{ task.title }} with {{ peer.title }}</text>'
                            '</template>')
                source = parent.read_text().replace('height="440px"', 'height="720px"')
                parent.write_text(source.replace('</div>', fragment + '</div>', 1))
                scenario_steps = json.loads(steps.read_text())
                i = scenario_steps.index({"click": "Reverse"})
                scenario_steps[i:i] = [{"assertVisible": "Alpha with Bravo"}, {"assertVisible": "Bravo with Alpha"}]
                scenario_steps.append({"assertHidden": "Alpha with Bravo"})
                steps.write_text(json.dumps(scenario_steps))
            if change == "new component site":
                extra = ('<Entry v-if="tasks.length === 2" v-model="draft" label="Extra" @submit="add">'
                         '<template #heading><text>Extra section</text></template></Entry>')
                parent.write_text(parent.read_text().replace("</Entry>", "</Entry>" + extra))
                scenario_steps = json.loads(steps.read_text())
                scenario_steps.insert(scenario_steps.index({"click": "Reverse"}), {"assertVisible": "Extra section"})
                scenario_steps.append({"assertHidden": "Extra section"})
                steps.write_text(json.dumps(scenario_steps))
            row = invoke(change, test)
            assert row["steps"] == len(json.loads(steps.read_text())), row
            assert row["host"] == first["host"] and row["cached"], row
            assert not row["units"] and not row["rebuilt"], row
        jobs = work / "jobs"
        shutil.copytree(ROOT / "examples/rust-jobs", jobs)
        steps = jobs / "test.json"
        test_jobs = [cli, "test", jobs / "App.rv", "--scenario", steps, "--engine", "native", "--json"]
        warm = invoke("jobs warm", test_jobs)
        assert warm["steps"] == 50
        clock = jobs / "Clock.rv"
        for edit, old, new in [("timer template", " ticks {{", " count {{"),
                               ("timer css", "gap: 6px", "gap: 8px")]:
            assert old in clock.read_text()
            clock.write_text(clock.read_text().replace(old, new))
            if edit == "timer template":
                steps.write_text(steps.read_text().replace(" ticks ", " count "))
            row = invoke(edit, test_jobs)
            assert row["steps"] == 50 and row["host"] == warm["host"] and row["cached"], row
            assert not row["units"] and not row["rebuilt"], row
        controlled = work / "controlled"
        shutil.copytree(ROOT / "apps/cli/tests/fixtures/rust/controlled", controlled)
        parent = controlled / "App.rv"
        steps = controlled / "test.json"
        child = controlled / "Field.rv"
        test = [cli, "test", parent, "--scenario", steps, "--engine", "native", "--json"]
        host = invoke("controlled warm", test)
        assert host["steps"] == 59
        for change, path, old, new in [
            ("model listener", parent, '@update:modelValue="request"', '@update:model-value="request($event)"'),
            ("nested model", parent, ':model-value="entry.value"', ':model-value="entry.value + \'\'"'),
            ("controlled child CSS", child, 'gap: 4px', 'gap: 7px'),
            ("direct model", parent, 'v-model:count="count"', 'v-model:count="count" key="new-stepper"'),
        ]:
            source = path.read_text(encoding="utf-8")
            assert source.count(old) == 1
            path.write_text(source.replace(old,new),encoding="utf-8")
            row = invoke(change, test)
            assert row["host"] == host["host"] and row["cached"] and row["steps"] == 59, row
            assert not row["units"] and not row["rebuilt"], row
        # Component bindings must remain data even when the edited template
        # introduces a new class candidate, expression or native listener.
        bindings = work / "bindings"
        shutil.copytree(ROOT / "apps/cli/tests/fixtures/rust/bindings", bindings)
        parent = bindings / "App.rv"
        # Give the click listener a typed argument before warming the host.
        # Changing that argument must change the measured width with no link.
        source = parent.read_text()
        for old, new in [('fn resize(&mut self)', 'fn resize(&mut self, size: i32)'),
                         ('self.width = 210;', 'self.width = size;'),
                         ('@click="resize()"', '@click="resize(210)"')]:
            assert source.count(old) == 1, old
            source = source.replace(old, new)
        parent.write_text(source)
        steps = bindings / "test.json"
        test = [cli, "test", parent, "--scenario", steps, "--engine", "native", "--json"]
        # Cargo check has its own metadata artifact. Measure the cold check
        # before ANY binding edits and forbid linking an application during it.
        cold = invoke("bindings cold check", [cli, "check", parent, "--engine", "native", "--json"])
        assert all(link == "false" for unit, link in cold["units"] if unit.startswith("ruvue_") and len(unit) == 38), cold
        host = invoke("bindings warm", test)
        assert host["steps"] == len(json.loads(steps.read_text()))
        for change, old, new, expected in [
            ("root visibility", 'v-show="visible"', 'v-show="visible && !locked"', None),
            ("root attributes", 'id="trigger"', ':id="\'trigger\'"', None),
            ("root style", "width + 'px'", "(width + 5) + 'px'", [(140, 145), (210, 215)]),
            # record() checks the argument against the newly selected model value.
            ("radio value", ':value="item.id" :disabled="item.locked" @change="record(item.id)"',
             ':value="item.id === 1 ? 11 : item.id" :disabled="item.locked" '
             '@change="record(item.id === 1 ? 11 : item.id)"',
             [("Selected 1 1", "Selected 11 11")]),
            ("class array", "[tone, wide ? { bold: true } : 'bold']", "[{ bold: true }, tone]", None),
            ("inline CSS", "height: 36px", "height: 39px", [(36, 39)]),
            ("scoped CSS", "#234567", "#234566", [("#234567", "#234566")]),
            ("class candidate", "</style>", ".extra { font-size: 16px; }\n</style>", None),
            ("root listener", '@click="resize(210)"', '@click="resize(218)"', [(215, 223)]),
        ]:
            source = parent.read_text()
            assert source.count(old) == 1, (change, old)
            parent.write_text(source.replace(old, new))
            for before, after in expected or []:
                text = steps.read_text()
                assert str(before) in text
                steps.write_text(text.replace(str(before), str(after)))
            row = invoke(change, test)
            assert row["host"] == host["host"] and row["cached"] and row["steps"] == host["steps"], row
            assert not row["units"] and not row["rebuilt"], row
            check = invoke("check " + change, [cli, "check", parent, "--engine", "native", "--json"])
            assert not check["units"] and not check["rebuilt"], check
        # A cache hit alone doesn't prove the host consumed the changed view.
        # Check A -> B -> A using the same script and actual rendered pixels.
        image = bindings / "screen.png"
        original = parent.read_text()
        colors = []
        for state, color in [("A", "#38516a"), ("B", "#aa2200"), ("restored", "#38516a")]:
            parent.write_text(original.replace("#38516a", color))
            check = invoke("check " + state, [cli, "check", parent, "--engine", "native", "--json"])
            assert not check["units"] and not check["rebuilt"], check
            row = invoke("render " + state, [cli, "render", parent, "--output", image, "--engine", "native", "--json"])
            assert row["host"] == host["host"] and row["cached"], row
            assert not row["units"] and not row["rebuilt"], row
            row["screen"] = fingerprint(image)[0]
            colors.append(row["screen"])
        assert colors[0] == colors[2] and colors[0] != colors[1], colors
        if args.cargo:
            app = work / "app"
            src = ROOT / "examples/rust-app"
            shutil.copytree(src / "src", app / "src")
            shutil.copy(src / "Cargo.lock", app)
            manifest = app / "Cargo.toml"
            manifest.write_text((src / "Cargo.toml").read_text().replace("../../crates", (ROOT / "crates").as_posix()))
            # The temporary application must link the renderer selected by prepare.
            if env.get("RUVIS_PATH"):
                renderer = Path(env["RUVIS_PATH"]).resolve()
                if (renderer / "crates/ruvis/Cargo.toml").is_file():
                    renderer = renderer / "crates/ruvis"
                with manifest.open("a", encoding="utf8") as output:
                    output.write("\n[patch.crates-io]\nruvis = {path=" + json.dumps(renderer.as_posix()) + "}\n")
                subprocess.run(["cargo", "update", "--offline", "-p", "ruvis", "--manifest-path", manifest],
                               cwd=app, check=True)
            # An unrelated Cargo project can have the same package and binary
            # names. Never publish this temporary app into its target directory.
            cargo_target = work / "cargo"
            for name in ("warm", "template", "css", "body"):
                file = app / "src" / {"css": "counter.css", "body": "counter.rs"}.get(name, "Counter.rv")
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
                    assert row["view"][0] == previous["view"][0], row
                else:
                    assert not row["units"] and row["source"] == initial["source"], row
                    assert row["view"][0] != previous["view"][0], row
                    assert row["host"] == initial["host"], row
                previous = row
            # Compile the static include as well, without rebuilding the renderer
            # and all its dependencies under another profile.
            invoke("cargo static", ["cargo", "rustc", "--manifest-path", manifest, "--locked",
                                    "--target-dir", cargo_target, "--", "-C", "debug-assertions=no"])
        print(json.dumps(results, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
