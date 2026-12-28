"""Exercise merged grid aliases on the original list, grid and profiling scenario."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
example = root / "examples/host-api"
cli = Path(sys.argv[1]).resolve(strict=True)
env = os.environ.copy()
env.pop("RUVIS_PATH", None)
renderer = ["--ruvis-path", str(Path(sys.argv[2]).resolve(strict=True))] if len(sys.argv) > 2 else []
with tempfile.TemporaryDirectory(prefix="merged-grid-") as folder:
    for engine in ["native", "quickjs", "v8"]:
        rust = engine == "native"
        src = (example / ("Collections.rv" if rust else "CollectionsScript.rv")).read_text(encoding="utf8")
        if rust:
            src = src.replace("C::Grid{", "C::MergedGrid{merges:vec![[[9998,98],[10000,100]]],")
            src = src.replace('([9999,99],"Last"', '([9998,99],"Last"')
        else:
            src = src.replace("collection:{grid:{", "collection:{mergedGrid:{merges:[[[9998,98],[10000,100]]],")
            src = src.replace('[[9999,99],"Last"', '[[9998,99],"Last"')
        assert "merges:" in src and '[9998,99],"Last"' in src
        if rust:
            src = src.replace("        list.profile(false);", """        let grid = h.document().get_element_by_id("sheet").unwrap();
        self.cell = grid.collection(C::Cells(vec![
            ([9998,98],"First".into()), ([9999,99],"Second".into())
        ])).unwrap_or_default();
        list.profile(false);""")
            src = src.replace('self.status="Reset complete".into();', """if matches!(h.take_result(self.cell),Some(Reply::Rejected)) {
                self.cell = h.document().get_element_by_id("sheet").unwrap().collection(C::Cell([9998,98])).unwrap();
                self.status="Reset complete".into();
            }""")
            src = src.replace('    fn verify(', """    fn read_back(&mut self, tasks: &mut Tasks<Self>) {
        if let Some(v) = data(tasks.host(),self.cell) {
            self.status = format!("Retained {}",v["label"].as_str().unwrap_or_default());
        }
    }
    fn verify(""").replace('    <text>{{ status }}', '    <button @click="read_back()">Read back</button>\n    <text>{{ status }}')
        scenario = Path(folder) / "scenario.json"
        steps = json.loads((example / "collections.json").read_text())
        if rust:
            steps += [{"click":"Read back"},
                          {"assertVisible":"Retained Last"}]
        scenario.write_text(json.dumps(steps))
        path = Path(folder) / "App.rv"
        path.write_text(src, encoding="utf8")
        for scale in [1, 2]:
            cmd = [cli, "test", path, "--scenario", scenario, "--engine", engine,
                   "--scale", str(scale), "--json", *renderer]
            result = subprocess.run(cmd, env=env, capture_output=True)
            if result.returncode:
                raise RuntimeError((result.stderr[-1600:], result.stdout[-1200:]))
            data = json.loads(result.stdout)
            assert data["ok"] and len(data["steps"]) == len(steps) and all(s["ok"] for s in data["steps"])
            print(engine, scale, "merged grid", len(data["steps"]), flush=True)
