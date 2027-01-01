"""Compare asynchronous CSS sources and fallback in both Rust hosts."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from PIL import Image

root = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve()
renderer = [] if sys.argv[2] == "crates.io" else ["--ruvis-path", str(Path(sys.argv[2]).resolve())]
font = root / "vendor/ruvis/tools/settings/InterVariable.ttf"
env = dict(os.environ, RUVUE_TEST_FONT=str(font), RUVUE_DEV_ROOT=str(root))
env.pop("RUVUE_DEV_HOST", None)
frames = []
(root / "target").mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    app = Path(tmp)
    (app / "src").mkdir()
    (app / "src/lib.rs").touch()
    (app / "assets").mkdir()
    shutil.copyfile(font, app / "assets/local face.ttf")
    (app / "Cargo.toml").write_text("""[workspace]
[package]
name = "font-resources"
version = "0.1.0"
edition = "2024"
[package.metadata.ruvue]
entry = "src/App.rv"
""", encoding="utf8")
    (app / "src/App.rv").write_text("""<script lang="rust">
use ruvue_runtime::resources::{ResourceKind,ResourceProvider,set_resource_provider};
use std::sync::atomic::{AtomicBool,Ordering};
struct Provider(AtomicBool);
impl ResourceProvider for Provider {
    fn load(&self, kind:ResourceKind, id:&str, _: &AtomicBool)->Result<Vec<u8>,String>{
        match (kind,id) {
            (ResourceKind::Font,"https://example.org/face.ttf") if !self.0.swap(true,Ordering::AcqRel) =>
                Ok(std::fs::read(std::env::var_os("RUVUE_TEST_FONT").unwrap()).unwrap()),
            (ResourceKind::Font,"demo://invalid")=> Ok(vec![0;24]),
            _=>Err("unexpected or duplicate request".into())
        }
    }
}
struct State { status:String }
impl State {
    fn conflict(&mut self,tasks:&mut Tasks<Self>) {
        let fonts=tasks.host().document().fonts();
        let face=web::FontFace::new("bRaNd".into(),vec![1,2,3]).unwrap();
        assert!(matches!(fonts.add(&face),Err(web::WebError::FontFamilyConflict)));
        assert!(!fonts.has(&face).unwrap());
        self.status="Reserved".into();
    }
}
fn init()->State{
    set_resource_provider(Provider(AtomicBool::new(false))).unwrap();
    State {status:String::new()}
}
</script>
<template><window width="460px" height="280px">
<div class="local">WWii AV office 123456789</div>
<div class="remote">WWii AV office 123456789</div>
<div class="second">WWii AV office 123456789</div>
<div class="fallback">WWii AV office 123456789</div>
<button @click="conflict()">Probe</button>
<text>{{ status }}</text>
</window></template>
<style>
@font-face { font-family: Brand; src: url("asset:///local%20face.ttf") format("truetype"); font-display:swap }
@font-face { font-family: Remote; src: url(HTTPS://EXAMPLE.org:443/face.ttf) }
@font-face { font-family: Other; src: url("https://example.org/face.ttf") }
@font-face { font-family: Broken; src: url("demo://invalid") }
div {width:460px;height:50px;font-size:24px}
.local {font-family:Brand, sans-serif}
.remote {font-family:Remote, sans-serif}
.second {font-family:Broken, Other, sans-serif}
.fallback {font-family:Broken, sans-serif}
</style>""", encoding="utf8")
    for mode, flags in [("rust-view", []), ("static-rust", ["--release"])]:
        name = mode + ".png"
        (app / "steps.json").write_text(json.dumps([{"screenshot": name}, {"click": "Probe"}, {"assertVisible":"Reserved"}]), encoding="utf8")
        p = subprocess.run([cli, "test", "--scenario", "steps.json", "--scale", "1", "--json", *renderer, *flags],
                           cwd=app, env=env, stdout=subprocess.PIPE, timeout=1200)
        report = json.loads(p.stdout)
        if p.returncode or not report["ok"] or report["execution"] != mode:
            raise RuntimeError(str(report)[-5000:])
        with Image.open(app / name) as im:
            frame = im.convert("RGB")
            rows = [frame.crop((0,y,460,y+50)).tobytes() for y in range(0,200,50)]
            if not (rows[0] == rows[1] == rows[2] and rows[0] != rows[3]):
                raise RuntimeError(f"{mode} font loading or fallback mismatch {[rows.index(r) for r in rows]}")
            frames.append(frame.tobytes())
        print(mode, "local, shared provider, ordered family fallback passed", flush=True)
    if frames[0] != frames[1]:
        raise RuntimeError("Font delivery paths disagree")
