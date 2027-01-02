"""Generate a Release window probe from a fresh RA18 meter. No snapshot submissions."""
from pathlib import Path
import os
import sys
import subprocess
from ra20 import prepare

WINDOW = r"""
    use std::sync::atomic::{AtomicUsize,Ordering};
    use std::time::Instant;
    let cpu=std::env::var_os("RA21_CPU").is_some();
    scene.prefer_skia_gpu(!cpu);
    scene.set_render_timing(true);
    let pending=Arc::new(AtomicUsize::new(0));
    let received=pending.clone();
    let sample=std::rc::Rc::new(std::cell::Cell::new(None));
    let record=sample.clone();
    let mut frames=Vec::with_capacity(160);
    let mut step=0;
    let mut last=Instant::now();
    let mut device=None;
    ruvis::desktop::run_with_frame_at_scale("Ruvue RA21",scene,1.,|_,_|{},
        move |scene|{
            let id=received.swap(0,Ordering::Acquire);
            if id==0 {return}
            let i=id-1;
            let bytes=meter::BYTES.load(Ordering::Relaxed);
            let start=Instant::now();
            if i%4<2 {
                let model=&mut state.bridge.model;
                std::mem::swap(model.lists.get_mut(list).unwrap(),&mut alternate);
                model.changes.get_mut().indices.entry(list.into()).or_default().insert(0);
                state.live.sync(scene,model).unwrap();
                assert_eq!(Inline::opacity(&state.live.mounted[&first].inline),Some(if i%2==0{0.5}else{0.75}));
            }else{
                let reply=state.bridge.probe(&mut state.live,scene,token,WebOp::ToggleClass("done".into(),None));
                assert!(matches!(reply,WebValue::Bool(on) if on==(i%2==0)));
            }
            record.set(Some((id,start,start.elapsed().as_nanos(),bytes)));
        },
        |scene,stats,wake|{
            let now=Instant::now();
            assert_eq!(scene.physical_size(),[440,440]);
            assert_eq!(stats.gpu_readback_bytes,0);
            assert!(stats.gpu_fallback.is_none() && !stats.skia_fallback);
            if let Some((id,start,sync,bytes))=sample.take(){
                assert_eq!(id,step);
                assert_eq!(stats.gpu_renderer.is_some(),!cpu);
                let d=stats.damage.expect("damage").edges();
                frames.push((id,sync,meter::BYTES.load(Ordering::Relaxed)-bytes,(now-start).as_nanos(),stats.present_time.unwrap().as_nanos(),
                    stats.paint_time.as_nanos(),stats.swap_time.as_nanos(),stats.vk_present_time.as_nanos(),
                    (now-last).as_nanos(),(d,stats.regions.len(),stats.regions.iter().map(|r|{let [x,y,a,b]=r.edges();(a-x)*(b-y)}).sum::<i32>()),stats.gpu_partial,stats.device_ns));
            }else if step!=0 {return}
            if step==0 {device=stats.gpu_renderer.clone();}
            if step==160 {assert!(wake.close());return}
            step+=1;
            last=Instant::now();
            let next=step;
            let signal=pending.clone();
            assert!(wake.update(move||{signal.store(next,Ordering::Release);Vec::new()}));
        }).unwrap();
    assert_eq!(frames.len(),160);
    println!("WINDOW {}",serde_json::to_string(&(device,frames)).unwrap());
}
"""

def generate(source,ruvis,out):
    prepare(source,ruvis,out)
    file=out/"main.rs"
    s=file.read_text(encoding="utf8").replace('fn main() { startup::mark("main");','fn unused_main() { startup::mark("main");')
    s=s.replace('#[test]\nfn revision_transaction(){','fn main(){')
    a=s.index('    let frames=std::env::var_os("RA18_RENDER")')
    b=s.index('let rows=[(state.live.mounted[&first]',a)
    s=s[:a]+s[b:s.index('meter::run("binding"',b)]+s[s.index('let token=state.live.mounted.iter()',b):s.index('meter::run("class"',b)]+WINDOW+s[s.index('mod meter {',b):]
    file.write_text(s,encoding="utf8")


def build(source,ruvis,out):
    from meter_stage import stage
    work = stage(generate,source,ruvis,out)
    target=Path(os.environ["RUVUE_CACHE_DIR"]).resolve()/"ruvis/cargo"
    import json, time
    started = time.perf_counter()
    result = subprocess.run(["cargo", "build", "--release", "--target-dir", target,
                             "--message-format=json-render-diagnostics"],
                            cwd=work, stdout=subprocess.PIPE, check=True)
    messages = (json.loads(line) for line in result.stdout.splitlines())
    hits = [m["fresh"] for m in messages if m["reason"] == "compiler-artifact"]
    print(json.dumps(dict(seconds=time.perf_counter()-started, fresh=sum(hits), artifacts=len(hits))))
    import shutil,tomllib
    name=tomllib.loads((work/"Cargo.toml").read_text())["package"]["name"]
    for item in (name+".exe","icudtl.dat"):
        shutil.copyfile(target/"release"/item,out/item)
    if work != out:
        from meter_stage import publish
        publish(out.parent)
    return out/(name+".exe")

if __name__=="__main__":
    print(build(*(Path(arg).resolve() for arg in sys.argv[1:])))
