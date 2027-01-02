"""Exercise the generated desktop host with deterministic native editor commands."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

TEST = r"""
#[test]
fn revision_transaction(){
    use ruvis::ui::Edit;
    store_document(decode_document(serde_json::from_str(include_str!("initial.json")).unwrap()).unwrap()).unwrap();
    let mut scene=Scene::new(440,440,1.).unwrap();
    let pending=Arc::new(std::sync::Mutex::new(None));
    let (tx,rx)=std::sync::mpsc::channel();
    let mut state=WindowState{
        watch:Some(ViewUpdates{paint_bound:0,probe:Default::default(),expiry:None,pending:pending.clone(),revisions:0,audit_present:None,snapshot_required:false,last:None,session:"test".into()}),
        bridge:Bridge::start(false, |_|{}, move||{let _=tx.send(());}).unwrap(), live:Live::new(),
        frame_trace:None,clipboard:None,watchdog:None,release_until:Default::default(),
        clocks:Default::default(),failure:None,
    };
    let flush=|state:&mut WindowState,scene:&mut Scene|{
        for _ in 0..8 {
            if state.bridge.settle(&mut state.live,scene,&rx).unwrap(){state.sync(scene);}
            assert_eq!(state.failure,None);
            if !state.bridge.session.worker.busy(){scene.render().unwrap();return;}
        }
        panic!("worker did not settle")
    };
    let gaps=|state:&WindowState,scene:&Scene,px:f32|state.live.mounted.values()
        .filter(|m|scene.properties(m.handle).unwrap().1.gap.height==length(px)).count();
    flush(&mut state,&mut scene);
    assert!(gaps(&state,&scene,10.)>0);
    assert_eq!(gaps(&state,&scene,11.),0);
    let editor=if include_str!("mode")=="keyed"{state.live.editors.last().unwrap()}else{&state.live.editors[0]};
    let h=state.live.mounted[editor].handle;
    scene.focus_preserving_modality(h).unwrap();
    scene.edit(Edit::Type("abc".into()));
    observe(&mut state,&mut scene);
    flush(&mut state,&mut scene);
    assert_eq!(scene.editor(h).unwrap().text(),"abc");
    scene.edit(Edit::Left(true));
    assert_eq!(scene.editor(h).unwrap().selected(),"c");
    if include_str!("mode")=="window" {
        let window=state.live.row_window.unwrap();
        assert_eq!((window.first,window.end),(0,1));
        let handle=state.live.mounted[&Key(window.parent,None)].handle;
        assert!(scene.scroll_to(handle,80.).unwrap());
        state.live.sync(&mut scene,&state.bridge.model).unwrap();
        let w=state.live.row_window.unwrap();
        assert_eq!((w.first,w.end),(1,2));
        let spec=&state.live.specs[w.root];
        let list=spec.list.unwrap();
        let field=spec.inline.iter().find(|(name,_)|*name=="opacity").unwrap().1.strip_prefix('.').unwrap();
        for bad in [0,1] {
            let mut rows=state.bridge.model.lists[list].iter().cloned().collect::<Vec<_>>();
            *rows[bad].get_mut(field).unwrap()="invalid".into();
            let original=state.bridge.model.lists.insert(list.into(),rows.into()).unwrap();
            assert_eq!(state.bridge.validate_declarations(&mut state.live,&mut scene),bad==0);
            state.bridge.model.lists.insert(list.into(),original);
            assert_eq!(state.live.window_offset(&scene,w.parent),80.);
        }
        return;
    }
    if include_str!("mode")=="keyed" {
        // Keep real v-for instances, a focused editor and repeated pure leaves
        // in one document. A suffix splice must leave the complete Key intact.
        let base=document().nodes.len();
        let handles=state.live.mounted.iter().map(|(k,m)|(k.clone(),m.handle)).collect::<Vec<_>>();
        assert!(handles.iter().any(|(k,_)|k.1.is_some()));
        let mut retired=None;
        for (from,to) in [(base,base+2),(base+2,base),(base,base+2)] {
            let payload=serde_json::to_string(&(from,to,base-1)).unwrap();
            state.live.declarations.insert(Key(from-1,None),WebDeclarations{opacity:Some((0.5,false)),class:None});
            assert!(state.apply_run(&mut scene,&payload).unwrap());
            assert!(state.live.declarations.is_empty());
            flush(&mut state,&mut scene);
            for (k,handle) in &handles {
                let mut shifted=k.clone();
                if k.0==base-1{shifted.0=to-1;}
                assert_eq!(state.live.mounted.get(&shifted).map(|m|m.handle),Some(*handle));
            }
            assert_eq!(scene.focused(),Some(h));
            assert_eq!(scene.editor(h).unwrap().selected(),"c");
            if to==base {
                assert!(scene.properties(retired.unwrap()).is_err());
            }else{
                let extra=state.live.mounted[&Key(base-1,None)].handle;
                assert_ne!(retired,Some(extra));
                retired=Some(extra);
            }
        }
        let rows=state.live.mounted.iter().filter_map(|(k,m)|
            (k.1.is_some() && Inline::opacity(&m.inline)==Some(0.75))
                .then(||(m.handle,paint_slot(&document(),k.0,m.variant)))).collect::<Vec<_>>();
        assert_eq!(rows.len(),2);
        let slot=rows[0].1;
        assert_eq!(rows[1].1,slot);
        let patch=|n|serde_json::json!([{"slots":[slot],"edges":{"gap.width":format!("length({n})")}}]).to_string();
        let check=|scene:&Scene,n:f32|for &(handle,_) in &rows {
            assert_eq!(scene.properties(handle).unwrap().1.gap.width,length(n));
        };
        check(&scene,8.);
        state.live.css_clocks.insert(rows[1].0,Default::default());
        assert!(!state.live.apply_style_edits(&mut scene,&patch(9),32_000_000.));
        state.live.css_clocks.remove(&rows[1].0);
        check(&scene,8.);
        // Each row has 10px padding at scale 1 (22² preflight), but the
        // full scene exceeds this budget only after applying the layout.
        assert!(!state.live.layout_fits(&mut scene,10_000.));
        assert!(!state.live.apply_style_edits(&mut scene,&patch(9),10_000.));
        assert!(state.live.style_edits.is_empty());
        check(&scene,8.);
        assert!(state.live.apply_style_edits(&mut scene,&patch(9),32_000_000.));
        check(&scene,9.);
        assert!(state.live.apply_style_edits(&mut scene,&patch(8),32_000_000.));
        check(&scene,8.);
        // An HMR edit changes the sheet while a binding owns the same edge.
        // The active occurrence keeps its value until the binding is removed.
        let both=|px|serde_json::json!([{"slots":[slot],"edges":{
            "padding.left":format!("length({px})"),"padding.right":format!("length({px})")}}]).to_string();
        let padding=|scene:&Scene,left:f32,right:f32|{
            let mut owned=0;
            for &(handle,_) in &rows {
                let pad=scene.properties(handle).unwrap().1.padding;
                if pad.left==length(15.) {owned+=1;} else {assert_eq!(pad.left,length(left));}
                assert_eq!(pad.right,length(right));
            }
            assert_eq!(owned,1);
        };
        padding(&scene,10.,14.);
        // An invalid late binding must fail off-scene. Lend the accepted
        // overlays to the trial without consuming the model's pending queue.
        let ids=state.live.mounted.iter().map(|(k,m)|(k.clone(),m.handle,m.instance)).collect::<Vec<_>>();
        scene.render().unwrap();
        let accepted=scene.pixels().to_vec();
        let model=&mut state.bridge.model;
        let key=state.live.mounted.iter().find(|(_,m)|m.handle==rows[0].0).unwrap().0;
        let spec=&state.live.specs[key.0];
        let list=spec.list.unwrap();
        let field=spec.inline.iter().find(|(name,_)|*name=="opacity").unwrap().1.strip_prefix('.').unwrap();
        let mut invalid=model.lists[list].iter().cloned().collect::<Vec<_>>();
        let row=invalid.last_mut().unwrap();
        assert_eq!(row[field],"0.75");
        *row.get_mut(field).unwrap()="invalid".into();
        let original=model.lists.insert(list.into(),invalid.into()).unwrap();
        model.changes.borrow_mut().indices.entry(list.into()).or_default().insert(1);
        assert!(!state.bridge.validate_declarations(&mut state.live,&mut scene));
        assert!(state.bridge.model.changes.borrow().indices[list].contains(&1));
        assert!(state.live.sync(&mut scene,&state.bridge.model).is_err());
        assert!(state.bridge.model.changes.borrow().indices[list].contains(&1));
        for (key,handle,id) in ids {
            let m=&state.live.mounted[&key];
            assert_eq!((m.handle,m.instance),(handle,id));
        }
        assert_eq!(scene.focused(),Some(h));
        assert_eq!(scene.editor(h).unwrap().selected(),"c");
        scene.render().unwrap();
        assert_eq!(scene.pixels(),accepted.as_slice());
        state.bridge.model.lists.insert(list.into(),original);
        state.live.sync(&mut scene,&state.bridge.model).unwrap();
        assert!(state.bridge.model.changes.borrow().indices.is_empty());
        let model=&mut state.bridge.model;
        let mut changed=model.lists[list].iter().cloned().collect::<Vec<_>>();
        *changed[1].get_mut(field).unwrap()="0.5".into();
        let original=model.lists.insert(list.into(),changed.into()).unwrap();
        model.changes.borrow_mut().indices.entry(list.into()).or_default().insert(1);
        state.live.sync(&mut scene,model).unwrap();
        scene.render().unwrap();
        let partial=scene.pixels().to_vec();
        assert!(partial!=accepted);
        assert_eq!(scene.editor(h).unwrap().selected(),"c");
        model.changes.borrow_mut().structural=true;
        state.live.sync(&mut scene,model).unwrap();
        scene.render().unwrap();
        assert!(scene.pixels()==partial.as_slice());
        model.lists.insert(list.into(),original);
        model.changes.borrow_mut().structural=true;
        state.live.sync(&mut scene,model).unwrap();
        // Even the unbound left edge fits with the active right binding.
        // Clearing both would expose an unsafe size.
        let hidden=serde_json::json!([{"slots":[slot],"edges":{
            "padding.left":"length(4096)","padding.right":"length(4096)",
            "padding.top":"length(2048)","padding.bottom":"length(2048)"}}]);
        assert!(!state.live.apply_style_edits(&mut scene,&hidden.to_string(),32_000_000.));
        assert!(state.live.style_edits.is_empty());
        padding(&scene,10.,14.);
        let mixed=serde_json::json!([{"slots":[slot],"edges":{
            "padding.left":"length(16)","padding.right":"length(12)"}}]);
        assert!(!state.live.apply_style_edits(&mut scene,&mixed.to_string(),32_000_000.));
        assert!(state.live.style_edits.is_empty());
        padding(&scene,10.,14.);
        assert!(state.live.apply_style_edits(&mut scene,&both(12),32_000_000.));
        padding(&scene,12.,14.);
        scene.edit(Edit::Type("d".into()));
        observe(&mut state,&mut scene);
        flush(&mut state,&mut scene);
        padding(&scene,12.,12.);
        assert!(state.live.apply_style_edits(&mut scene,&both(10),32_000_000.));
        padding(&scene,10.,10.);
        assert!(state.live.style_edits.is_empty());
        return;
    }
    // Differential check on the existing fixture, also covering duplicate ACKs,
    // gaps across later syncs, editor state and the snapshot fallback barrier.
    let (key,m)=state.live.mounted.iter().find(|(_,m)|scene.properties(m.handle).unwrap().1.gap.height==length(10.)).unwrap();
    let id=paint_slot(&document(),key.0,m.variant);
    let stack=m.handle;
    let (button,b)=state.live.mounted.iter().find(|(key,_)| document().nodes[key.0].tag=="button").unwrap();
    let color_id=paint_slot(&document(),button.0,b.variant);
    let button_handle=b.handle;
    let message=|base,body:&str| *pending.lock().unwrap()=Some(format!("{} {body}",watch_wire::header("test",base,base+1,body.as_bytes())));
    let dup=serde_json::json!([{"slots":[id,id],"edges":{"gap.height":"length(4)"}}]);
    assert!(!state.live.apply_style_edits(&mut scene,&dup.to_string(),32_000_000.));
    let repeated=serde_json::json!([
        {"slots":[id,color_id],"edges":{"gap.height":"length(4)"}},
        {"slots":[id],"edges":{"gap.height":"length(8)"}}
    ]);
    assert!(!state.live.apply_style_edits(&mut scene,&repeated.to_string(),32_000_000.));
    assert!(state.live.style_edits.is_empty());
    let delta=|px:u32|format!("!{}",serde_json::json!([{"slots":[id],"edges":{"gap.height":format!("length({px})")}},{"slots":[color_id],"edges":{},"background":1193046}]));
    scene.render().unwrap();
    let initial_pixels=scene.pixels().to_vec();
    // A valid edit can still exceed the raster budget after layout. Exercise
    // rollback of all three edge groups and a simultaneous visual change.
    let oversize=serde_json::json!([
        {"slots":[id],"edges":{"padding.left":"length(4096)","padding.right":"length(4096)",
         "padding.top":"length(4096)","padding.bottom":"length(4096)",
         "margin.top":"length(3)","gap.height":"length(23)"}},
        {"slots":[color_id],"edges":{},"background":1193046}
    ]);
    let before=scene.properties(stack).unwrap().1.clone();
    assert!(!state.live.apply_style_edits(&mut scene,&oversize.to_string(),32_000_000.));
    // A lower test budget permits the padding itself but rejects the resolved
    // layout. Check that a real post-apply failure reverses every edge group.
    let small=oversize.to_string().replace("length(4096)","length(4)");
    assert!(!state.live.apply_style_edits(&mut scene,&small,1024.));
    assert_eq!(scene.properties(stack).unwrap().1,&before);
    assert_eq!(scene.focused(),Some(h));
    assert_eq!(scene.editor(h).unwrap().selected(),"c");
    assert!(state.live.style_edits.is_empty());
    scene.render().unwrap();
    assert!(scene.pixels()==initial_pixels, "rollback changed pixels");

    for _ in 0..2 {
        message(0,&delta(14));
        state.reload(&mut scene).unwrap();
        assert_eq!(state.watch.as_ref().unwrap().revisions,1);
        assert!(gaps(&state,&scene,14.)>0);
        assert_eq!(scene.editor(h).unwrap().selected(),"c");
    }
    scene.render().unwrap();
    assert!(matches!(scene.properties(button_handle).unwrap().0,Visual::Panel(ui::Ink::Rgb(1193046),_)));
    let local=scene.pixels().to_vec();
    assert_ne!(local,initial_pixels);
    state.live.viewport=[0.;2];
    state.sync(&mut scene);
    scene.render().unwrap();
    assert_eq!(local,scene.pixels());
    let mut oracle:serde_json::Value=serde_json::from_str(include_str!("initial.json")).unwrap();
    oracle["styles"][id]["layout"]["gap.height"]=serde_json::json!("length(14)");
    oracle["styles"][color_id]["background"]=serde_json::json!(1193046);
    message(1,&oracle.to_string());
    state.reload(&mut scene).unwrap();
    flush(&mut state,&mut scene);
    assert!(state.live.style_edits.is_empty());
    assert_eq!(local,scene.pixels());
    assert!(!state.live.apply_style_edits(&mut scene,&delta(500000)[1..],32_000_000.));
    scene.set_scroll_y(stack,true).unwrap();
    message(2,&delta(16));
    state.reload(&mut scene).unwrap();
    assert!(state.watch.as_ref().unwrap().snapshot_required);
    scene.set_scroll_y(stack,false).unwrap();
    message(2,&delta(16));
    state.reload(&mut scene).unwrap();
    assert_eq!(state.watch.as_ref().unwrap().revisions,2);
    assert!(gaps(&state,&scene,14.)>0);
    let body=include_str!("next.json").trim();
    let send=|base|*pending.lock().unwrap()=Some(format!("{} {body}",watch_wire::header("test",base,base+1,body.as_bytes())));
    send(7);
    assert!(state.reload(&mut scene).unwrap_err().contains("Stale"));
    send(2);
    scene.edit(Edit::Preedit("x".into(),None));
    assert!(scene.editor(h).unwrap().composing());
    state.reload(&mut scene).unwrap();
    assert!(pending.lock().unwrap().is_some());
    scene.edit(Edit::Cancel);
    state.reload(&mut scene).unwrap();
    flush(&mut state,&mut scene);
    if include_str!("mode")=="reparent" {
        let fresh=state.live.mounted[&state.live.editors[0]].handle;
        assert_ne!(h,fresh);
        assert!(scene.properties(h).is_err());
        assert_eq!(scene.editor(fresh).unwrap().text(),"abc");
        return;
    }
    assert_eq!(scene.focused(),Some(h));
    assert_eq!(scene.editor(h).unwrap().selected(),"c");
    assert!(gaps(&state,&scene,11.)>0);
    assert_eq!(gaps(&state,&scene,10.),0);
    let first=document();
    send(2);
    state.reload(&mut scene).unwrap();
    assert!(Arc::ptr_eq(&first,&document()));
    assert_eq!(state.watch.as_ref().unwrap().revisions,3);
    assert!(!state.watch.as_ref().unwrap().snapshot_required);
    scene.edit(Edit::Undo);
    assert_eq!(scene.editor(h).unwrap().text(),"");
    scene.edit(Edit::Redo);
    assert_eq!(scene.editor(h).unwrap().text(),"abc");
    // Validate malformed references, same-revision snapshot retry and the
    // accumulated paint budget without allocating an oversized document.
    let mut partial:serde_json::Value=serde_json::from_str(body).unwrap();
    partial["styles"].as_array_mut().unwrap().remove(0);
    let first_node=partial["nodes"].as_array_mut().unwrap().remove(0);
    let offset=first_node["bindings"]["byte"].as_u64().unwrap()+1;
    let packet=format!("%{}",serde_json::json!([[0],[[0,offset]],partial]));
    for rows in [serde_json::json!([[0,0],[0,1]]),serde_json::json!([[999999,0]])] {
        message(3,&format!("%{}",serde_json::json!([[0],rows,partial])));
        state.reload(&mut scene).unwrap();
        assert!(state.watch.as_ref().unwrap().snapshot_required);
        assert_eq!(state.watch.as_ref().unwrap().revisions,3);
        state.watch.as_mut().unwrap().snapshot_required=false;
    }
    message(3,&format!("%{}",serde_json::json!([[0,0],[],partial])));
    state.reload(&mut scene).unwrap();
    assert!(state.watch.as_ref().unwrap().snapshot_required);
    message(3,&packet);
    state.reload(&mut scene).unwrap();
    assert_eq!(state.watch.as_ref().unwrap().revisions,3);
    send(3);
    state.reload(&mut scene).unwrap();
    flush(&mut state,&mut scene);
    message(4,&packet);
    state.reload(&mut scene).unwrap();
    flush(&mut state,&mut scene);
    assert_eq!(state.watch.as_ref().unwrap().revisions,5);
    assert_eq!(document().nodes[0].bindings.byte,offset as usize);
    assert_eq!(scene.editor(h).unwrap().text(),"abc");
    state.watch.as_mut().unwrap().paint_bound=rvui::LIMIT;
    message(5,&packet);
    state.reload(&mut scene).unwrap();
    assert!(state.watch.as_ref().unwrap().snapshot_required);
    assert_eq!(state.watch.as_ref().unwrap().revisions,5);
}
"""


def run_case(cli, out, mode, *, scale=False):
    out.mkdir(parents=True)
    root = Path(__file__).resolve().parents[1]
    shutil.copytree(root / "examples/rust-tasks", out / "fixture", ignore=shutil.ignore_patterns("target"))
    entry = out / "fixture/App.rv"
    component = out / "fixture/Entry.rv"
    if mode in ("keyed", "window"):
        source = entry.read_text(encoding="utf8").replace(
            "tasks: vec![]", 'tasks: vec![Task { id: 1, title: "First".into(), done: false }]')
        source = source.replace("</template>", '<div/><div/><div/><input aria-label="Suffix" v-model="draft"/></template>')
        source = source.replace('class="row" v-for=', 'class="row" :style="{ opacity: fade, paddingLeft: task.inset, paddingRight: inset }" v-for=')
        source = source.replace("impl State {", 'impl State { fn fade(&self)->String { "0.75".into() } fn inset(&self)->String { if self.draft == "abc" { "14px" } else { "" }.into() }')
        source = source.replace('done: false }]', 'done: false }, Task { id: 2, title: "Second".into(), done: false }]')
        source = source.replace("struct Task {", "struct Task { inset: String,")
        source = source.replace("Task { id: 1,", 'Task { inset: "15px".into(), id: 1,')
        source = source.replace("Task { id: 2,", 'Task { inset: String::new(), id: 2,')
        source = source.replace("self.tasks.push(Task {", "self.tasks.push(Task { inset: String::new(),")
        if scale:
            a=source.index("tasks: vec![")
            b=source.index("],",a)+1
            source=source[:a]+'tasks: (1..=1667).map(|id|Task { inset:String::new(), id, title:format!("Task {id}"), done:false }).collect()'+source[b:]
            source=source.replace('<div class="stack">','<div class="stack"><div><div class="source"/><div class="sink"/></div>')
            source=source.replace("</style>", ".source:hover + .sink { opacity: 0.5; }\n</style>")
            if scale=="verify":
                source=source.replace("1..=1667","1..=2").replace('<text class="label"', '<div class="tile" :class="{ marked: task.done }"/><text class="label"')
                source=source.replace("</style>", """
.source, .sink, .tile {width:16px;height:16px;background:#112233;}
.marked {background:#ff0000;}
</style>""")
        if mode == "window":
            source = source.replace('<div class="row"','<div id="results" class="viewport"><div class="row"').replace(
                "      </div>\n    </div>", "      </div></div>\n    </div>").replace(
                ".row {", ".viewport {display:flex;flex-direction:column;overflow-y:auto;height:80px;flex-shrink:0}\n.row { height:80px; flex-shrink:0;")
        entry.write_text(source, encoding="utf8")
    def flatten_entry():
        body = component.read_text(encoding="utf8")
        before = ".entry { display: flex; flex-direction: column; gap: 6px; }"
        assert before in body
        component.write_text(body.replace(before, ".entry { display: contents; }"), encoding="utf8")
    if mode == "contents":
        flatten_entry()
    out = out / "harness"
    out.mkdir()
    (out / "mode").write_text(mode, encoding="utf8")
    for name in ("initial", "next"):
        if mode == "reparent" and name == "next":
            flatten_entry()
        if name == "next":
            source = entry.read_text(encoding="utf8")
            entry.write_text(source.replace("gap: 10px", "gap: 11px").replace(
                "<Entry ", "<text>Extra {{ draft }}</text><Entry "), encoding="utf8")
        data = json.loads(subprocess.check_output([cli, "build", entry, "--json"]))
        view = Path(data["view"])
        if name == "initial":
            host = view.parent
            for item in ("Cargo.toml", "Cargo.lock", "main.rs"):
                shutil.copy2(host / item, out)
        else:
            assert host == view.parent and not data["rebuilt"], (host, view, data["rebuilt"])
        shutil.copy2(view, out / (name + ".json"))
    # Build the harness separately without modifying the cache.
    with (out / "main.rs").open("a", encoding="utf8") as generated:
        if scale:
            generated.write(TEST[:TEST.index("    let editor=")]+("""
    assert!(state.live.mounted.len()>=10000);
    assert!(state.live.specs.iter().any(|t|!t.relations.is_empty()));
    let first=state.live.order.iter().find(|k|state.live.specs[k.0].list.is_some()).unwrap().clone();
    let rows=[(state.live.mounted[&first].handle,())];
    // large probe
}
""").replace(">=10000",">=30" if scale=="verify" else ">=10000"))
        else:
            generated.write(TEST)
    if scale:
        return
    cache = Path(os.environ["RUVUE_CACHE_DIR"])
    env = os.environ.copy()
    if mode == "window":
        env["RUVUE_EXPERIMENTAL_WINDOW"] = "results"
    subprocess.run(["cargo", "test", "--locked", "--target-dir", cache / "ruvis/cargo",
                    "revision_transaction", "--", "--nocapture"], cwd=out, check=True, env=env)


def main(cli, out):
    for mode in ("window", "keyed", "ordinary", "contents", "reparent"):
        print(mode, flush=True)
        run_case(cli, out / mode, mode)


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
