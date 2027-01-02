"""Stage probes for the generated Rust Tasks host. Run with the same SDK as ra11."""
from pathlib import Path
import runpy
import sys
import ra11

RUST = r"""
mod audit {
    use std::{cell::RefCell,time::Instant,sync::atomic::Ordering::Relaxed};
    use super::meter::BYTES;
    #[derive(Default)]
    struct Log {
        start:Option<(Instant,usize)>,
        spans:Vec<(&'static str,u128,usize)>,
        counts:[usize;12],
        frame:Option<super::ui::Stats>,
    }
    thread_local! {static LOG:RefCell<Log>=RefCell::default();}
    pub fn begin(){
        LOG.with_borrow_mut(|l|{
            l.spans.clear();
            l.spans.reserve(64);
            l.counts.fill(0);
            l.start=Some((Instant::now(),BYTES.load(Relaxed)));
        });
    }
    pub fn hit(i:usize,n:usize){LOG.with_borrow_mut(|l|l.counts[i]+=n);}
    thread_local! { static DETAIL:std::cell::Cell<bool>=const{std::cell::Cell::new(false)}; }
    pub fn detail(on:bool){DETAIL.set(on);}
    pub fn focus(f:impl FnOnce()->bool)->bool{
        if !DETAIL.get(){return f()}
        let t=Instant::now();
        let answer=f();
        let elapsed=t.elapsed().as_nanos();
        hit(10,1);
        hit(11,elapsed as usize);
        answer
    }
    pub fn mark(name:&'static str){
        LOG.with_borrow_mut(|l|{
            if let Some((t,b))=l.start {
                let now=Instant::now();
                let bytes=BYTES.load(Relaxed);
                l.spans.push((name,(now-t).as_nanos(),bytes-b));
                l.start=Some((now,bytes));
            }
        });
    }
    pub fn frame(stats:super::ui::Stats){LOG.with_borrow_mut(|l|l.frame=Some(stats));}
    pub fn end(name:&str,i:usize){
        LOG.with_borrow_mut(|l|{
            l.start=None;
            if let Some(stats)=l.frame.take(){
                eprintln!("FRAME {} {} {} {} {} {} {} {} {} {:?}",
                    stats.layout_passes,stats.collected,stats.measurements,stats.painted,
                    stats.regions.len(),stats.layout_time.as_nanos(),stats.paint_time.as_nanos(),
                    stats.collect_time.as_nanos(),stats.compute_time.as_nanos(),
                    stats.damage.map(|r|r.edges()).unwrap_or_default());
            }
            if i>=2 {eprintln!("TRACE {} {} {:?} {:?}",name,i,l.spans,l.counts);}
        });
    }
}
"""
FRAME = r"""
            if let Some(editor)=focused_editor {assert_eq!(scene.focused(),Some(editor));}
            audit::mark("tail");
            if frames {
                let stats=scene.render().unwrap();
                audit::mark("render");
                audit::frame(stats);
            }
"""


def instrument(s):
    def before(marker, code, start=0):
        nonlocal s
        i=s.index(marker,start)
        s=s[:i]+code+'\n'+s[i:]

    def after(marker, code, start=0):
        nonlocal s
        i=s.index(marker,start)+len(marker)
        s=s[:i]+'\n'+code+s[i:]

    s=s.replace('static BYTES:','pub(super) static BYTES:',1)+RUST
    before('step(i);','crate::audit::begin();',s.index('pub fn run(name:&str'))
    after('NODES.load(Relaxed)));}','crate::audit::end(name,i);',s.index('pub fn run(name:&str'))
    before('let rows=[(state.live.mounted[&first]', '''
    let frames=std::env::var_os("RA18_RENDER").is_some();
    scene.set_render_timing(true);
    let focused_editor=if std::env::var_os("RA19_FOCUS").is_some(){
        let editor=state.live.editors.iter().map(|k|state.live.mounted[k].handle)
            .find(|&h|scene.focus_preserving_modality(h).is_ok()).expect("visible editor");
        state.live.sync(&mut scene,&state.bridge.model).unwrap();
        assert_eq!(scene.focused(),Some(editor));
        Some(editor)
    }else{None};
    if frames {scene.render().unwrap();}
    ''')
    before('eprintln!("RA11 mounts=', '''
        if frames {
            meter::run("native",|i|{
                scene.set_opacity(rows[0].0,if i%2==0 {0.5}else{0.75}).unwrap();
            });
            meter::run("idle",|_|{
            });
        }
    ''')
    before('eprintln!("RA11 mounts=', 'if focused_editor.is_some(){eprintln!("RA19 focus verified");}')
    for case in ('binding','class','mixed','native','idle'):
        before('\n            });' if case in ('native','idle') else '\n        });', FRAME,s.index('meter::run("'+case+'"'))
    pos=s.index('fn sync_batch(')
    for marker,name in [
        ('self.sync_view(scene, model,','setup'),
        ('self.sync_standard(scene,model)?','view'),
        ('self.sync_graphics(scene)?','events_tail'),
        ('if self.fixed.is_none() || !self.specs[0].fonts','graphics'),
        ('self.commit_popovers(scene)?','resources'),
        ('let mut desired = self.plan','selection'),
        ('let mut orders = Vec::new();','plan'),
        ('let mut styled_text = vec![];','mount_setup'),
        ('self.apply_child_order(scene, orders)?','patch')]:
        before(marker,'audit::mark("'+name+'");',pos)
    pos=s.index('fn sync_standard(')
    for marker,name in [
        ('state.bound.prepare','events_start'),('let mounted=&self.mounted','retain'),
        ('if repeats && blocks.is_none()','order'),('for (key,m) in preorder','links'),('document.finish();','document'),
        ('for (key,m) in ordered()','finish'),
        ('let mut subscriptions=state.subscriptions.borrow_mut();','router')]:
        before(marker,'audit::mark("'+name+'");',pos)
    for marker,n in [
        ('state.bound.retain(|key,(h,id,binding)|{',0),
        ('for (key,m) in preorder {',1),('for (key,m) in ordered(){',2),
        ('if let Some(el)=existing && state.bound.contains_key(key){',3),
        ('for (key, m) in mounted.iter() {',4),
        ('for (key, m) in mounted.iter() {',5),
        ('for (ordinal,mut d) in desired.into_iter().enumerate() {',6)]:
        start=s.index(['fn sync_standard(','fn style_states(','let faces=&specs[0].fonts;','fn sync_changes('][0 if n<4 else n-3])
        after(marker,f'audit::hit({n},1);',start)
    s=s.replace('m.with_source_text(spec,|text|document.append_text(owner,text));',
                'm.with_source_text(spec,|text|{audit::hit(7,1);audit::hit(8,text.len());document.append_text(owner,text)});')
    after("links.reserve(order.len());","audit::hit(9,order.len());",pos)
    after("pub fn run(name:&str,mut step:impl FnMut(usize)){",
          'crate::audit::detail(std::env::var_os("RA18_DETAIL").is_some());')
    s=s.replace("!scene.focus_eligible(m.handle)", "!audit::focus(||scene.focus_eligible(m.handle))",1)
    assert 'audit::hit(7' in s
    return s


if __name__=='__main__':
    cli,out=[Path(x).resolve() for x in sys.argv[1:]]
    runpy.run_path(str(Path(__file__).parents[1]/'check-watch-transaction.py'))['run_case'](
        cli,out,'keyed',scale='large')
    ra11.main(out/'harness',out/'meter','large',instrument)
