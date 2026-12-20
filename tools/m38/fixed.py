"""Check template-selected scene intervals against the full path in one native binary."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

cli = Path(sys.argv[1]).resolve()
here = Path(__file__).resolve().parent
env = os.environ.copy()
env.pop("RUVUE_EXPERIMENTAL_WINDOW", None)
env.update(RUVUE_TEST_ROWS="100", RUVUE_TRACE="1", RUVUE_VIEW_WATCH="1")

with tempfile.TemporaryDirectory(dir=Path("target")) as folder:
    entry = Path(folder) / "Editors.rv"
    (entry.parent / "EditorRow.rv").write_bytes((here / "EditorRow.rv").read_bytes())
    original = (here / "Editors.rv").read_text(encoding="utf8")

    def run(cmd, *args):
        proc = subprocess.run([cli, cmd, entry, "--engine", "native", "--json", *args],
                              capture_output=True, env=env, timeout=300)
        return json.loads(proc.stdout)

    entry.write_text(original, encoding="utf8")
    info = run("test", "--scenario", here / "editors.json")
    assert info["ok"], info.get("diagnostics")
    for mode, count in [("fixed", 10), ("none", 100)]:
        entry.write_text(original.replace('"fixed"', json.dumps(mode)), encoding="utf8")
        view = run("emit")["view"]
        view["mode"] = "inspect"
        command = json.dumps(dict(command="measure", scale=1, theme="light"))
        steps = [{"wheel":{"at":[30,80],"deltaY":480}}, {"assertVisible":"Row 20"}]
        result = subprocess.run([info["executable"], command], env=env, capture_output=True,
                                input=json.dumps(view)+"\n"+json.dumps(steps)+"\n", encoding="utf8", timeout=90)
        assert result.returncode == 0, result.stderr[-800:]
        roots = [f["trace"]["sceneRowRoots"] for f in json.loads(result.stdout.splitlines()[1])]
        assert roots == [count, count], roots
        print(mode, roots)
    for source, message in [
        (original.replace('"fixed"', '"unknown"'), "Expected windowing"),
        (original.replace("overflow-y:", "gap:2px; overflow-y:"), "Fixed windowing requires"),
    ]:
        entry.write_text(source, encoding="utf8")
        info = run("tree")
        assert not info["ok"] and message in str(info["diagnostics"]), info.get("diagnostics")
