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
    let mut state=WindowState{
        watch:Some(ViewUpdates{pending:pending.clone(),revisions:0,last:None,session:"test".into()}),
        bridge:Bridge::start(||{}).unwrap(), live:Live::new(),armed:false,
        clocks:Default::default(),failure:None,
    };
    fn flush(state:&mut WindowState,scene:&mut Scene){
        for _ in 0..8 {
            if state.bridge.settle().unwrap(){state.sync(scene);}
            assert_eq!(state.failure,None);
            if !state.bridge.session.worker.busy(){scene.render().unwrap();return;}
        }
        panic!("worker did not settle")
    }
    flush(&mut state,&mut scene);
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
    assert_eq!(scene.focused(),Some(h));
    assert_eq!(scene.editor(h).unwrap().selected(),"c");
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


def main(cli, out):
    out.mkdir(parents=True)
    root = Path(__file__).resolve().parents[1]
    shutil.copytree(root / "examples/rust-tasks", out / "fixture", ignore=shutil.ignore_patterns("target"))
    entry = out / "fixture/App.rv"
    out = out / "harness"
    out.mkdir()
    for name in ("initial", "next"):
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


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
