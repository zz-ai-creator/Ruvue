"""Conformance of package asset URLs in the view and static hosts."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image

root = Path(__file__).resolve().parents[2]
cli = Path(sys.argv[1]).resolve()
renderer = [] if sys.argv[2] == "crates.io" else ["--ruvis-path", str(Path(sys.argv[2]).resolve())]
env = dict(os.environ, RUVUE_DEV_ROOT=str(root))
env.pop("RUVUE_DEV_HOST", None)
(root / "target").mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    app = Path(tmp)
    (app / "src").mkdir()
    (app / "src/lib.rs").touch()
    (app / "media").mkdir()
    (app / "media/a b.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#ff0033"/></svg>', encoding="utf8")
    (app / "src/App.rv").write_text("""<script lang="rust">
use ruvue_runtime::resources::{Cancellation, ResourceKind, ResourceProvider, font_face, set_resource_provider};
use std::sync::atomic::{AtomicBool,Ordering};
struct Provider(AtomicBool);
impl ResourceProvider for Provider {
    fn load(&self,kind:ResourceKind,id:&str,_:&AtomicBool)->Result<Vec<u8>,String>{
        match (kind,id) {
            (ResourceKind::Font,"https://example.org/font.ttf")=>Ok(vec![1,2,3]),
            (ResourceKind::Image,"https://example.org/a.svg") if !self.0.swap(true,Ordering::AcqRel) =>
                Ok(br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#0066ff"/></svg>"##.to_vec()),
            _=>Err("unexpected or duplicate request".into())
        }
    }
}
struct State {}
fn init()->State{
    set_resource_provider(Provider(AtomicBool::new(false))).unwrap();
    let face=font_face("Brand".into(),"HTTPS://EXAMPLE.org:443/font.ttf",|_|None,&Cancellation::default()).unwrap();
    assert_eq!(face.family(),"Brand");
    State {}
}
</script>
<template><window width="180px" height="120px">
<img src="asset:///a%20b.svg" alt="First" width="20px" height="20px"/>
<img src="/assets/a%20b.svg" alt="Second" width="20px" height="20px"/>
<div style="width:20px;height:20px;background-image:url(asset:///a%20b.svg);background-size:cover;background-repeat:no-repeat"></div>
<img src="HTTPS://EXAMPLE.org:443/dir/../a.svg" alt="Provider" width="20px" height="20px"/>
<div style="width:20px;height:20px;background-image:url(https://example.org/a.svg);background-size:cover;background-repeat:no-repeat"></div>
</window></template>""", encoding="utf8")
    frames = []
    for mode in ("copy", "embed"):
        (app / "Cargo.toml").write_text(f"""[workspace]
[package]
name = "display-resources"
version = "0.1.0"
edition = "2024"
[package.metadata.ruvue]
entry = "src/App.rv"
[package.metadata.ruvue.assets]
root = "media"
mode = "{mode}"
""",encoding="utf8")
        for delivery, flags in [("rust-view", []), ("static-rust", ["--release"])]:
            name = f"{mode}-{delivery}.png"
            (app / "steps.json").write_text(json.dumps([{"screenshot": name}]),encoding="utf8")
            p = subprocess.run([cli, "test", "--scenario", "steps.json", "--scale", "1", "--json", *renderer, *flags],
                               cwd=app,env=env,stdout=subprocess.PIPE,timeout=1200)
            report = json.loads(p.stdout)
            if p.returncode or not report["ok"] or report["execution"] != delivery:
                raise RuntimeError(str(report)[-3000:])
            with Image.open(app / name) as im:
                frame = im.convert("RGB")
                if sum(n for n,c in frame.getcolors(100000) if c == (255,0,51)) < 1100:
                    raise RuntimeError("Expected two SVG images and one CSS background")
                if sum(n for n,c in frame.getcolors(100000) if c == (0,102,255)) < 750:
                    raise RuntimeError("Expected one shared provider load for img and CSS")
                frames.append(frame.tobytes())
            print(mode, delivery, "images and CSS background rendered", flush=True)
    if any(frame != frames[0] for frame in frames):
        raise RuntimeError("Package modes or delivery paths differ")
