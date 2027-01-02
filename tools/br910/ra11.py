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
        let mut samples=Vec::with_capacity(200);
        for i in 0..220 {
            COPIES.store(0,Relaxed); NODES.store(0,Relaxed);
            if i==20 {KEYS.store(0,Relaxed);OPACITY.store(0,Relaxed);}
            let before=BYTES.load(Relaxed);
            let start=std::time::Instant::now();
            step(i);
            let ns=start.elapsed().as_nanos();
            if i>=20 {samples.push((ns,BYTES.load(Relaxed)-before,COPIES.load(Relaxed),NODES.load(Relaxed)));}
        }
        if matches!(name,"opacity"|"binding") {assert_eq!(OPACITY.load(Relaxed),200);}
        samples.sort_unstable();
        eprintln!("RA11 {name} p50_ns={} p95_ns={} avg_bytes={} copies={} planned={} keys={}",samples[99].0,samples[189].0,
            samples.iter().map(|s|s.1).sum::<usize>()/200,samples.iter().map(|s|s.2).sum::<usize>(),samples.iter().map(|s|s.3).sum::<usize>(),KEYS.load(Relaxed));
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

def main(source, out):
    assert (source / "mode").read_text() == "keyed"
    shutil.copytree(source, out)
    file = out / "main.rs"
    s = file.read_text(encoding="utf8")
    begin = s.index("self.app.service_web(|instance,op| {") + len("self.app.service_web(|instance,op| {")
    end = s.index("V::Bool(applied)", begin) + len("V::Bool(applied)")
    s += METER + """
impl Bridge {
    fn probe(&self, live:&mut Live, scene:&mut Scene, instance:u64, op:ruvue_runtime::app::WebOp)->ruvue_runtime::app::WebValue {
""" + s[begin:end] + "\n}}\n"
    marker = "        check(&scene,8.);"
    assert marker in s
    s = s.replace(marker, marker + PROBE, 1)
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
    file.write_text(s, encoding="utf8")
    subprocess.run(["cargo","test","--locked","--target-dir",Path(os.environ["RUVUE_CACHE_DIR"])/"ruvis/cargo",
                    "revision_transaction","--","--nocapture"],cwd=out,check=True)


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
