"""Measure the UI half of a generated keyed watch harness. Never patch a cached host."""
from pathlib import Path
import os
import shutil
import subprocess
import sys

METER = r"""
mod meter {
    use std::alloc::{GlobalAlloc,Layout,System};
    use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
    struct Meter;
    #[global_allocator] static ALLOC:Meter=Meter;
    static BYTES:AtomicUsize=AtomicUsize::new(0);
    pub static KEYS:AtomicUsize=AtomicUsize::new(0);
    pub static COPIES:AtomicUsize=AtomicUsize::new(0);
    pub static OPACITY:AtomicUsize=AtomicUsize::new(0);
    pub static NODES:AtomicUsize=AtomicUsize::new(0);
    unsafe impl GlobalAlloc for Meter {
        unsafe fn alloc(&self,l:Layout)->*mut u8 {
            BYTES.fetch_add(l.size(),Relaxed);
            unsafe{System.alloc(l)}
        }
        unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
        unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8 {
            BYTES.fetch_add(n,Relaxed);
            unsafe{System.realloc(p,l,n)}
        }
    }
    pub fn run(name:&str,mut step:impl FnMut(usize)){
        OPACITY.store(0,Relaxed);
        const N:usize=__N__;
        const WARM:usize=if N==10 {2} else {N/10};
        let mut samples=Vec::with_capacity(N);
        for i in 0..N+WARM {
            COPIES.store(0,Relaxed); NODES.store(0,Relaxed);
            if i==WARM {KEYS.store(0,Relaxed);OPACITY.store(0,Relaxed);}
            let before=BYTES.load(Relaxed);
            let start=std::time::Instant::now();
            step(i);
            let ns=start.elapsed().as_nanos();
            if i>=WARM {samples.push((ns,BYTES.load(Relaxed)-before,COPIES.load(Relaxed),NODES.load(Relaxed)));}
        }
        if matches!(name,"opacity"|"binding") {assert_eq!(OPACITY.load(Relaxed),N);}
        samples.sort_unstable();
        eprintln!("RA11 {name} p50_ns={} p95_ns={} avg_bytes={} copies={} planned={} keys={}",samples[N/2-1].0,samples[(95*N).div_ceil(100)-1].0,
            samples.iter().map(|s|s.1).sum::<usize>()/N,samples.iter().map(|s|s.2).sum::<usize>(),samples.iter().map(|s|s.3).sum::<usize>(),KEYS.load(Relaxed));
    }
}
"""

PROBE = r"""
        use ruvue_runtime::app::{WebOp,WebValue};
        let instance=state.live.mounted[&Key(base+1,None)].instance;
        let commands=[patch(9),patch(8)];
        meter::run("gap",|i|{
            assert!(state.live.apply_style_edits(&mut scene,&commands[i%2],32_000_000.));
            check(&scene,if i%2==0{9.}else{8.});
        });
        meter::run("opacity",|i|{
            let value=if i%2==0{"0.6"}else{""};
            let reply=state.bridge.probe(&mut state.live,&mut scene,instance,WebOp::InlineOpacity(Some((value.into(),false)),false));
            assert!(matches!(reply,WebValue::Text(ref s) if s==if i%2==0{""}else{"0.6"}));
            let m=&state.live.mounted[&Key(base+1,None)];
            assert_eq!(Inline::opacity(&m.inline),if i%2==0{Some(0.6)}else{None});
        });
        assert!(state.live.declarations.is_empty());
        let key=state.live.mounted.iter().find(|(_,m)|m.handle==rows[0].0).unwrap().0.clone();
        let spec=&state.live.specs[key.0];
        let list=spec.list.unwrap();
        let field=spec.inline.iter().find(|(name,_)|*name=="opacity").unwrap().1.strip_prefix('.').unwrap();
        let mut alternate=state.bridge.model.lists[list].iter().cloned().collect::<Vec<_>>();
        *alternate[0].get_mut(field).unwrap()="0.5".into();
        let mut alternate=alternate.into();
        meter::run("binding",|i|{
            let model=&mut state.bridge.model;
            std::mem::swap(model.lists.get_mut(list).unwrap(),&mut alternate);
            model.changes.get_mut().indices.entry(list.into()).or_default().insert(0);
            state.live.sync(&mut scene,model).unwrap();
            assert_eq!(state.live.mounted.values().filter(|m|Inline::opacity(&m.inline)==Some(0.5)).count(),usize::from(i%2==0));
        });
        let token=state.live.mounted.iter().find(|(k,_)|state.live.specs[k.0].query_classes.iter()
            .map(query_class_entry).any(|(name,g,l)|name=="done" && g==0 && l!=0)).unwrap().1.instance;
        meter::run("class",|i|{
            let reply=state.bridge.probe(&mut state.live,&mut scene,token,WebOp::ToggleClass("done".into(),None));
            assert!(matches!(reply,WebValue::Bool(on) if on==(i%2==0)));
            assert_eq!(state.live.by_instance(token).unwrap().1.classes&(1<<13)!=0,i%2==0);
        });
        let alpha=WebOp::InlineOpacity(Some(("0.6".into(),false)),false);
        assert!(matches!(state.bridge.probe(&mut state.live,&mut scene,token,alpha),WebValue::Text(_)));
        meter::run("mixed",|i|{
            let reply=state.bridge.probe(&mut state.live,&mut scene,token,WebOp::ToggleClass("done".into(),None));
            assert!(matches!(reply,WebValue::Bool(on) if on==(i%2==0)));
            assert_eq!(Inline::opacity(&state.live.by_instance(token).unwrap().1.inline),Some(0.6));
            assert_eq!(state.live.by_instance(token).unwrap().1.classes&(1<<13)!=0,i%2==0);
        });
        let clear=WebOp::InlineOpacity(Some((String::new(),false)),false);
        assert!(matches!(state.bridge.probe(&mut state.live,&mut scene,token,clear),WebValue::Text(ref v) if v=="0.6"));
        assert!(state.live.declarations.is_empty());
        eprintln!("RA11 mounts={}",state.live.mounted.len());
"""

VERIFY = r"""
    let find=|name:&str|state.live.order.iter().find(|k|state.live.specs[k.0].query_classes.iter()
        .map(query_class_entry).any(|(n,_,_)|n==name)).unwrap().clone();
    let origin=find("source");
    let tile=find("marked");
    let panel=state.live.mounted[&tile].instance;
    let editor=state.live.mounted[state.live.editors.last().unwrap()].handle;
    scene.focus_preserving_modality(editor).unwrap();
    state.live.sync(&mut scene,&state.bridge.model).unwrap();
    let event_target=state.live.native_events.document.borrow().element(token).unwrap();
    for enabled in [true,false] {
        assert!(matches!(state.bridge.probe(&mut state.live,&mut scene,token,
            WebOp::ToggleClass("done".into(),None)),WebValue::Bool(v) if v==enabled));
        let doc=state.live.native_events.document.borrow();
        assert!(matches!(doc.query(token,WebOp::Matches(".done".into())),WebValue::Bool(v) if v==enabled));
        assert_eq!(doc.element(token),Some(event_target));
        assert_eq!(scene.focused(),Some(editor));
    }
    scene.render().unwrap();
    let idle=scene.pixels().to_vec();
    let [x,y,_,_]=scene.layout_bounds(state.live.mounted[&origin].handle).unwrap().unwrap();
    scene.pointer_move(x as i32+4,y as i32+4);
    state.live.sync(&mut scene,&state.bridge.model).unwrap();
    scene.render().unwrap();
    let hovered=scene.pixels().to_vec();
    assert!(idle!=hovered);
    meter::NODES.store(0,std::sync::atomic::Ordering::Relaxed);
    assert!(matches!(state.bridge.probe(&mut state.live,&mut scene,panel,
        WebOp::ToggleClass("marked".into(),None)),WebValue::Bool(true)));
    assert!(meter::NODES.load(std::sync::atomic::Ordering::Relaxed)<state.live.mounted.len());
    assert!(matches!(state.live.native_events.document.borrow().query(panel,
        WebOp::Matches(".marked".into())),WebValue::Bool(true)));
    scene.render().unwrap();
    let local=scene.pixels().to_vec();
    assert!(local!=hovered);
    state.bridge.model.changes.borrow_mut().structural=true;
    state.live.sync(&mut scene,&state.bridge.model).unwrap();
    scene.render().unwrap();
    assert!(scene.pixels()==local.as_slice());
    let doc=state.live.native_events.document.borrow();
    assert!(matches!(doc.query(panel,WebOp::Matches(".marked".into())),WebValue::Bool(true)));
    assert_eq!(doc.element(token),Some(event_target));
"""

def main(source, out, scale=False, instrument=None):
    assert (source / "mode").read_text() == "keyed"
    shutil.copytree(source, out)
    file = out / "main.rs"
    s = file.read_text(encoding="utf8")
    begin = s.index("self.app.service_web(|instance,op| {") + len("self.app.service_web(|instance,op| {")
    end = s.index("V::Bool(applied)", begin) + len("V::Bool(applied)")
    meter=METER.replace("__N__", "10" if scale else "200")
    s += meter + """
impl Bridge {
    fn probe(&self, live:&mut Live, scene:&mut Scene, instance:u64, op:ruvue_runtime::app::WebOp)->ruvue_runtime::app::WebValue {
""" + s[begin:end] + "\n}}\n"
    marker = "    // large probe" if scale else "        check(&scene,8.);"
    assert marker in s
    probe=PROBE
    if scale:
        probe="use ruvue_runtime::app::{WebOp,WebValue};"+PROBE[PROBE.index("let key=state.live"):]
        probe=probe.replace("find(|(k,_)|state.live.specs","find(|(k,_)|k.row()==first.row() && state.live.specs")
        probe=probe.replace("state.live.mounted.values().filter(|m|Inline::opacity(&m.inline)==Some(0.5)).count()", "usize::from(Inline::opacity(&state.live.mounted[&first].inline)==Some(0.5))")
    if scale=="verify":
        probe+=VERIFY
    s = s.replace(marker, marker + "\n" + probe, 1)
    marker = "        if let (Some(start), Some(p)) = (timer, &mut self.profile) {"
    point = s.rindex(marker, 0, s.index("p.planned += desired.len()"))
    s = s[:point] + "        meter::NODES.fetch_add(desired.len()+extra+local.as_ref().map_or(0,|p|p.paint_nodes.len()),std::sync::atomic::Ordering::Relaxed);\n" + s[point:]
    marker = "Some(id.clone())"
    begin = s.index("let path = if let Some(field) = t.key")
    point = s.index(marker,begin)
    s = s[:point]+"meter::KEYS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);"+s[point:]
    begin = s.index("fn apply_style_edits(")
    end = s.index("let writes =", begin)
    part = s[begin:end]
    assert "current.clone()" in part
    part = part.replace("current.clone()", "{meter::COPIES.fetch_add(1,std::sync::atomic::Ordering::Relaxed);current.clone()}")
    s = s[:begin] + part + s[end:]
    for call in ["scene.set_opacity(h, fx.opacity)", "scene.set_opacity(node.handle,target)"]:
        s = s.replace(call, "{meter::OPACITY.fetch_add(1,std::sync::atomic::Ordering::Relaxed);" + call + "}")
    if instrument:
        s=instrument(s)
    file.write_text(s, encoding="utf8")
    target = Path(os.environ["RUVUE_CACHE_DIR"])/"ruvis/cargo"
    command = ["cargo","test","--locked","--target-dir",target,
               "revision_transaction","--","--nocapture"]
    if not os.getenv("RU_METER_STAGE"):
        subprocess.run(command, cwd=out, check=True)
        return

    import hashlib
    import re
    from meter_stage import stage
    work = stage(lambda src, _, dest: shutil.copytree(src, dest), out, None, out)
    result = subprocess.run(command, cwd=work, stderr=subprocess.PIPE)
    sys.stderr.buffer.write(result.stderr)
    result.check_returncode()
    match = re.search(r"Running unittests main.rs \((.*\.exe)\)", result.stderr.decode("utf8"))
    if not match or not Path(match[1]).resolve().is_relative_to(target.resolve()):
        raise ValueError("missing managed test binary")
    shutil.copyfile(match[1], out/"meter.exe")
    shutil.copyfile(target/"debug/icudtl.dat", out/"icudtl.dat")
    (out/"meter.sha256").write_text(hashlib.sha256((out/"meter.exe").read_bytes()).hexdigest())



if __name__ == "__main__":
    import runpy
    if sys.argv[1] in ("--large","--verify"):
        scale=sys.argv[1][2:]
        cli,out=map(lambda x:Path(x).resolve(),sys.argv[2:])
        runpy.run_path(str(Path(__file__).parents[1]/"check-watch-transaction.py"))["run_case"](cli,out,"keyed",scale=scale)
        main(out/"harness",out/"meter",scale)
    else:
        main(*(Path(arg).resolve() for arg in sys.argv[1:]))
