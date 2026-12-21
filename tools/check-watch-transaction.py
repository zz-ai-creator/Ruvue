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
        watch:Some(ViewUpdates{pending:pending.clone(),revisions:0,last:None,session:"test".into()}),
        bridge:Bridge::start(move||{let _=tx.send(());}).unwrap(), live:Live::new(),
        frame_trace:None,clipboard:None,watchdog:None,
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
    let h=state.live.mounted[&state.live.editors[0]].handle;
    scene.focus_preserving_modality(h).unwrap();
    scene.edit(Edit::Type("abc".into()));
    observe(&mut state,&mut scene);
    flush(&mut state,&mut scene);
    assert_eq!(scene.editor(h).unwrap().text(),"abc");
    scene.edit(Edit::Left(true));
    assert_eq!(scene.editor(h).unwrap().selected(),"c");
    let body=include_str!("next.json").trim();
    let send=|base|*pending.lock().unwrap()=Some(format!("{} {body}",watch_wire::header("test",base,base+1,body.as_bytes())));
    send(7);
    assert!(state.reload(&mut scene).unwrap_err().contains("Stale"));
    send(0);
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
    send(0);
    state.reload(&mut scene).unwrap();
    assert!(Arc::ptr_eq(&first,&document()));
    assert_eq!(state.watch.as_ref().unwrap().revisions,1);
    scene.edit(Edit::Undo);
    assert_eq!(scene.editor(h).unwrap().text(),"");
    scene.edit(Edit::Redo);
    assert_eq!(scene.editor(h).unwrap().text(),"abc");
}
"""


def run_case(cli, out, mode):
    out.mkdir(parents=True)
    root = Path(__file__).resolve().parents[1]
    shutil.copytree(root / "examples/rust-tasks", out / "fixture", ignore=shutil.ignore_patterns("target"))
    entry = out / "fixture/App.rv"
    component = out / "fixture/Entry.rv"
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
        generated.write(TEST)
    cache = Path(os.environ["RUVUE_CACHE_DIR"])
    subprocess.run(["cargo", "test", "--locked", "--target-dir", cache / "ruvis/cargo",
                    "revision_transaction", "--", "--nocapture"], cwd=out, check=True)


def main(cli, out):
    for mode in ("ordinary", "contents", "reparent"):
        print(mode, flush=True)
        run_case(cli, out / mode, mode)


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
