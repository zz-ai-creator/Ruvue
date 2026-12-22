"""Build a test-only CLI from a clean archive. No changes to production files."""
import io
import subprocess
import sys
import tarfile
from pathlib import Path

root = Path(sys.argv[1]).resolve()
root.mkdir(parents=True, exist_ok=False)
with tarfile.open(fileobj=io.BytesIO(subprocess.check_output(
        ["git", "archive", "58ae430eef0b5a1515e2879eca5965b77d3d1730"]))) as archive:
    archive.extractall(root, filter="data")


def patch(name, before, after):
    p = root / name
    s = p.read_text(encoding="utf8")
    assert s.count(before) == 1, name
    p.write_text(s.replace(before, after), encoding="utf8", newline="\n")


patch("apps/cli/src/ruvis_preview.inc", "match app.step(step) {",
      """let start=std::time::Instant::now();
                let outcome=app.step(step);
                let us=start.elapsed().as_micros();
                if let Ok(path)=std::env::var("EDITOR_STEP_LOG"){
                    use std::io::Write as _;
                    writeln!(std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap(),"{} {}",i,us).unwrap();
                }
                match outcome {""")
if "--window" in sys.argv:
    marker = 'if t.multiline { scene.text_area(h, name, value) }'
    patch("crates/ruvue-backend-ruvis/src/emit/runtime.inc",marker,
          """if t.multiline {
                    scene.text_area(h,name,value).and_then(|_|scene.set_editor_window(h,true))
                }""")
subprocess.run(["cargo","build","--locked","-p","ruvue-cli"],cwd=root,check=True)
