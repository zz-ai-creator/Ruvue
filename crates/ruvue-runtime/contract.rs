use ruvue_runtime::{Error, Scalar, ScriptEngine, Value};
pub fn contract(mut e: Box<dyn ScriptEngine>) {
    for v in [
        Value::Undefined,
        Value::Null,
        true.encode(),
        42.encode(),
        "Hello 🌐".to_string().encode(),
    ] {
        e.set("item", v.clone()).unwrap();
        assert_eq!(e.get("item").unwrap(), v);
    }
    e.register(
        "first",
        Box::new(|a| a.first().cloned().ok_or(Error::Closed)),
    )
    .unwrap();
    e.eval("function echo(x) { return first(x,42) }").unwrap();
    assert_eq!(e.call("echo", &[3.encode()]).unwrap(), 3.encode());
    assert!(e.call("missing", &[]).is_err());
    assert!(e.eval("first()").is_err());
    assert!(e.eval("({})").is_err());
    assert!(
        e.eval("throw Error('broken')")
            .unwrap_err()
            .to_string()
            .contains("broken")
    );
    assert_eq!(e.eval("1+2").unwrap(), 3.encode());
    let lifetime = pixel_contract(e.as_mut());
    projection_contract(e.as_mut());
    setup_contract(e);
    assert!(lifetime.upgrade().is_none(), "VM retained the pixel host");
}

fn pixel_contract(engine: &mut dyn ScriptEngine) -> std::sync::Weak<()> {
    use ruvue_runtime::app::{Host, Viewport, WebOp, WebValue};
    let host = Host::default();
    host.present(Viewport::default());
    host.install(engine).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let owner = std::sync::Arc::new(());
    let lifetime = std::sync::Arc::downgrade(&owner);
    host.wake_ui(move || {
        let _keep = &owner;
        let _ = tx.send(());
    });
    let ui = std::thread::spawn(move || {
        let mut saved = None;
        for _ in 0..4 {
            rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert!(host.service_web(|id, op| {
                assert_eq!(id, 7);
                match op {
                    WebOp::PutImageData(image, [-1, 0]) => {
                        assert_eq!(image.data, [255, 129, 33, 255]);
                        saved = Some(image);
                        WebValue::Bool(true)
                    }
                    WebOp::GetImageData([-1, 0], [1, 1]) => WebValue::Pixels(saved.take().unwrap()),
                    _ => panic!("unexpected pixel request"),
                }
            }));
        }
    });
    engine.eval(r#"
        (() => {
            const p = __rvPixels, args = ["7",-1,0,1,1];
            if (p(...args,new Uint8Array(3)) || p("7",0,0,1024,1024)) throw Error("bounds");
            let last;
            for (const offset of [1,4]) {
                const bytes = new Uint8Array(12);
                bytes.set([255,129,33,255],offset);
                const view = offset === 4 ? new Uint32Array(bytes.buffer,offset,1) : bytes.subarray(offset,offset+4);
                if (!p(...args,view)) throw Error("upload");
                bytes.fill(0);
                const read = new Uint8Array(p(...args));
                if (read.join() !== "255,129,33,255" || (last && last[0] !== 9)) throw Error("ownership");
                read[0] = 9;
                last = read;
            }
        })()
    "#).unwrap();
    ui.join().unwrap();
    assert!(lifetime.upgrade().is_some());
    lifetime
}

fn setup_contract(mut engine: Box<dyn ScriptEngine>) {
    let source = concat!(
        "(()=>{'use strict';",
        include_str!("../ruvue-compiler/src/setup.js"),
        r#"
        const slots=[{value:7},{value:1},{value:0},{value:0}];
        globalThis.__rvRef=i=>slots[i];
        const scope=__scope({a:0,b:1,result:2,other:3},[],["a"]);
        const a=scope.input("a",0);
        const b=scope.ref("b",1);
        const alias=__scope({linked:1},[],["linked"]).ref("linked",99);
        let runs=0;
        const result=scope.computed("result",()=>{runs++;return a.value>0?a.value:b.value});
        const other=scope.computed("other",()=>result.value*2);
        __rvDerive();
        alias.value=5;
        __rvDerive();
        if (runs!==1 || other.value!==14 || b.value!==5) throw Error("cache");
        slots[0].value=0;
        __rvDerive();
        if (runs!==2 || slots[3].value!==10) throw Error("dependency switch");
        const emit=scope.event(["string","int"],(s,i)=>{b.value=i});
        emit("update",6);
        if (other.value!==12) throw Error("event");
        for (const invalid of [()=>a.value=0,()=>result.value=0,()=>emit(),()=>emit(1,2),
            ()=>emit("x",1.5),()=>emit("x",1,2)]) {
            let rejected=false;
            try { invalid(); } catch (_) { rejected=true; }
            if (!rejected) throw Error("invalid write or payload accepted");
        }
        })()
        "#
    );
    engine.eval(source).unwrap();
}
use ruvue_runtime::{Kind, Mode, Session};
use std::{cell::Cell, rc::Rc};

pub fn reactive(e: Box<dyn ScriptEngine>) {
    let src = r#"
      const fields=Array.from({length:256},(_,i)=>__rvRef(i));
      const x=fields[0];
      let turns=0;
      x.value=8;
      function update(arg){
        const a=x.value;
        x.value=x.value+arg;
        turns++;
        Promise.resolve().then(()=>{x.value+=turns});
      }
      function revert(){let old=x.value;x.value++;x.value=old}
      function many(n){for(let i=0;i<n;i++)fields[i].value=i+1}
      function fail(){many(256);fields[255].value=0.5}
    "#;
    let incoming = Rc::new(Cell::new(5));
    let calls = Rc::new(Cell::new(0));
    let (mut session, init) = Session::mount(e, src, &[Kind::Int; 256], {
        let incoming = incoming.clone();
        let calls = calls.clone();
        move |id| {
            assert_eq!(id, 0);
            calls.set(calls.get() + 1);
            Ok(incoming.get().encode())
        }
    })
    .unwrap();
    assert_eq!(init.entries, [(0, 8.encode())]);
    assert_eq!(calls.get(), 0);
    for (value, expected) in [(5, 8), (4, 8)] {
        incoming.set(value);
        let patch = session.dispatch("update", &[2.encode()]).unwrap();
        assert_eq!(patch.mode, Mode::Incremental);
        assert_eq!(patch.entries, [(0, expected.encode())]);
    }
    assert_eq!(calls.get(), 2);
    assert_eq!(session.dispatch("revert", &[]).unwrap().mode, Mode::Idle);
    for (n, mode, packets) in [
        (0, Mode::Idle, 0),
        (1, Mode::Incremental, 1),
        (64, Mode::Incremental, 1),
        (65, Mode::Incremental, 2),
        (127, Mode::Incremental, 2),
        (128, Mode::Batch, 2),
        (129, Mode::Batch, 2),
        (256, Mode::Batch, 2),
        (3, Mode::Incremental, 1),
    ] {
        let patch = session.dispatch("many", &[n.encode()]).unwrap();
        assert_eq!(patch.mode, mode);
        assert_eq!(patch.packets, packets);
        assert_eq!(
            patch.entries,
            (0..n)
                .map(|i| (i as usize, (i + 1).encode()))
                .collect::<Vec<_>>()
        );
    }
    assert_eq!(calls.get(), 3);
    let err = session.dispatch("fail", &[]).unwrap_err();
    assert!(err.to_string().contains("int32"), "{err:?}");
    assert_eq!(session.dispatch("update", &[]), Err(Error::Closed));
}
pub fn lazy_batch(e: Box<dyn ScriptEngine>) {
    let source = r#"
        const refs=Array.from({length:130},(_,i)=>i%3===0 ? undefined : __rvRef(i));
        function update(){refs.forEach((r,i)=>{if(r) r.value=i})}
        function mount(){refs[0]=__rvRef(0);refs[0].value=42}
        function project(){
            __rvProject(3, 41);
            refs[3] = __rvRef(3);
            if (refs[3].value !== 41) throw Error("lost pending projection");
            refs[3].value++;
            __rvProject(3, refs[3].value + 1);
        }
    "#;
    let (mut session, _) =
        Session::mount(e, source, &[Kind::Int; 130], |_| panic!("blind write")).unwrap();
    let patch = session.dispatch("update", &[]).unwrap();
    assert_eq!(patch.mode, Mode::Batch);
    assert_eq!(patch.packets, 2);
    assert_eq!(
        patch.entries,
        (0..130)
            .filter(|i| i % 3 != 0)
            .map(|i| (i as usize, i.encode()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        session.dispatch("mount", &[]).unwrap().entries,
        [(0, 42.encode())]
    );
    assert_eq!(
        session.dispatch("project", &[]).unwrap().entries,
        [(3, 43.encode())]
    );
}

pub fn scalars(e: Box<dyn ScriptEngine>) {
    let source = r#"const values=Array.from({length:4},(_,i)=>__rvRef(i));
    function set(){values[1].value=true;values[2].value=1.25;values[3].value="hello 🌐"}
    function bad(){values[0].value=undefined}"#;
    let (mut s, _) = Session::mount(
        e,
        source,
        &[Kind::Int, Kind::Bool, Kind::Float, Kind::String],
        |_| panic!("blind writes should never read"),
    )
    .unwrap();
    let patch = s.dispatch("set", &[]).unwrap();
    assert_eq!(patch.mode, Mode::Batch);
    assert_eq!(
        patch.entries,
        [
            (1, true.encode()),
            (2, 1.25f32.encode()),
            (3, "hello 🌐".to_string().encode())
        ]
    );
    assert!(s.dispatch("bad", &[]).is_err());
    s.close();
}

pub fn predictive_reads(e: Box<dyn ScriptEngine>) {
    let source = r#"
      const a=Array.from({length: 257},(_,i)=>__rvRef(i));
      function sum(n) {
        let result=0;
        for(let i=0;i<n;i++) result+=a[i].value;
        a[0].value=result+1;
      }
      function cold(){sum(1)}
    "#;
    let calls = Rc::new(Cell::new(0));
    let version = Rc::new(Cell::new(1));
    const KINDS: [Kind; 257] = {
        let mut types = [Kind::Int; 257];
        types[256] = Kind::String;
        types
    };
    let (mut s, _) = Session::mount(e, source, &KINDS, {
        let calls = calls.clone();
        let version = version.clone();
        move |i| {
            assert!(i < 256);
            calls.set(calls.get() + 1);
            Ok(version.get().encode())
        }
    })
    .unwrap();
    for (event, n, expected_reads) in [
        ("sum", 200, 200),
        ("sum", 256, 256),
        ("cold", 1, 1),
        ("sum", 256, 256),
        ("sum", 1, 256),
        ("sum", 1, 1),
    ] {
        let current = version.get();
        let patch = s.dispatch(event, &[n.encode()]).unwrap();
        assert_eq!(patch.entries, [(0, (current * n + 1).encode())]);
        assert_eq!(calls.replace(0), expected_reads);
        version.set(current + 1);
    }
}

pub fn frame(e: Box<dyn ScriptEngine>) {
    let input = Rc::new(Cell::new(2));
    let host = input.clone();
    let (mut s, _) = Session::mount(
        e,
        r#"
 const a=__rvRef(0),b=__rvRef(1);
 function add(){a.value+=b.value}
 function later(){Promise.resolve().then(()=>a.value++)}
 function reset(){a.value=0}
 function fail(){throw Error("abort")}
 "#,
        &[Kind::Int, Kind::Int],
        move |i| Ok(if i == 0 { 0 } else { host.get() }.encode()),
    )
    .unwrap();
    s.enqueue("add", &[]).unwrap();
    input.set(3);
    s.enqueue("later", &[]).unwrap();
    s.enqueue("add", &[]).unwrap();
    let p = s.flush_frame().unwrap();
    assert_eq!(p.entries, [(0, 6.encode())]);
    assert_eq!(p.packets, 1);
    assert_eq!(s.flush_frame().unwrap().mode, Mode::Idle);
    for _ in 0..128 {
        s.enqueue("add", &[]).unwrap()
    }
    s.enqueue("reset", &[]).unwrap();
    assert_eq!(s.flush_frame().unwrap().mode, Mode::Idle);
    s.enqueue("add", &[]).unwrap();
    assert!(s.enqueue("fail", &[]).is_err());
    assert!(matches!(s.flush_frame(), Err(Error::Closed)));
}

use ruvue_runtime::{MAX_BYTES, MAX_EVENTS, Policy, Worker};
use std::time::Duration;
type Factory = fn() -> ruvue_runtime::Result<Box<dyn ScriptEngine>>;
const WAIT: Duration = Duration::from_secs(3);

pub fn async_transport(factory: Factory) {
    let caller = std::thread::current().id();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut w = Worker::spawn(
        move || {
            assert_ne!(caller, std::thread::current().id());
            factory()
        },
        r#"
        const n=__rvRef(0), m=__rvRef(1);
        function add(x){ n.value+=x; Promise.resolve().then(()=>m.value=n.value); }
        function scale(){ n.value=m.value*2; }
        function fail(){ n.value=123; throw Error("failure"); }
    "#,
        &[Kind::Int, Kind::Int],
        vec![0.encode(), 0.encode()],
        move || {
            let _ = tx.send(());
        },
    )
    .unwrap();
    rx.recv_timeout(WAIT).unwrap();
    assert!(w.poll().unwrap().unwrap().is_empty());
    w.push("add", vec![2.encode()], Policy::Ordered).unwrap();
    w.push("scale", vec![], Policy::Ordered).unwrap();
    w.submit().unwrap();
    // New host edit while the previous result is still in flight.
    w.edit(0, 30.encode()).unwrap();
    w.push("add", vec![1.encode()], Policy::Ordered).unwrap();
    rx.recv_timeout(WAIT).unwrap();
    assert_eq!(w.poll().unwrap().unwrap(), [(1, 0, 2.encode())]);
    w.submit().unwrap();
    assert_eq!(
        w.checkpoint(WAIT).unwrap(),
        [(0, 1, 31.encode()), (1, 0, 31.encode())]
    );
    for i in 1..=10000 {
        w.push("add", vec![i.encode()], Policy::Latest).unwrap();
    }
    for _ in 0..10000 {
        w.push("add", vec![1.encode()], Policy::Accumulate).unwrap();
    }
    assert_eq!(w.queued(), 2);
    w.submit().unwrap();
    assert_eq!(w.checkpoint(WAIT).unwrap()[0].2, 20031.encode());
    assert!(w.edit(0, true.encode()).is_err());
    w.push("add", vec![1.encode()], Policy::Ordered).unwrap();
    w.edit(0, 5.encode()).unwrap();
    w.push("add", vec![2.encode()], Policy::Ordered).unwrap();
    w.submit().unwrap();
    assert_eq!(
        w.checkpoint(WAIT).unwrap(),
        [(0, 2, 7.encode()), (1, 0, 7.encode())]
    );
    w.push("fail", vec![], Policy::Ordered).unwrap();
    w.submit().unwrap();
    assert!(w.checkpoint(WAIT).is_err());
}
pub fn profiling(factory: Factory) {
    let mut w = Worker::spawn(
        factory,
        r#"
        const label = __rvRef(0);
        function rename(next) {
            if (globalThis.__rvBindingStats) {
                __rvBindingStats.evaluated++;
                __rvBindingStats.reused += 3;
            }
            label.value = next;
        }
        "#,
        &[Kind::String],
        vec![String::new().encode()],
        || {},
    )
    .unwrap();
    w.checkpoint(WAIT).unwrap();
    let rename = |w: &mut Worker, value: &str| {
        w.push("rename", vec![value.to_owned().encode()], Policy::Latest)
            .unwrap();
    };
    rename(&mut w, "first");
    w.submit().unwrap();
    w.set_profiling(true);
    w.checkpoint(WAIT).unwrap();
    assert_eq!(w.take_profile(), Default::default());

    rename(&mut w, "obsolete");
    rename(&mut w, "é");
    w.submit().unwrap();
    // Totals include transferred entries discarded at the UI's revision check.
    w.edit(0, "host".to_owned().encode()).unwrap();
    assert!(w.checkpoint(WAIT).unwrap().is_empty());
    rename(&mut w, "last");
    w.submit().unwrap();
    assert_eq!(
        w.checkpoint(WAIT).unwrap(),
        [(0, 1, "last".to_owned().encode())]
    );
    let stats = w.take_profile();
    let entry = std::mem::size_of::<(usize, u64, Value)>();
    assert_eq!(
        (stats.batches, stats.events, stats.patch_entries),
        (2, 2, 2)
    );
    assert_eq!((stats.evaluated, stats.reused), (2, 6));
    assert_eq!(stats.patch_bytes, 2 * entry + 6);
    assert_eq!(
        stats.input_bytes,
        2 * std::mem::size_of::<Value>() + 6 + entry + 4
    );
    assert!(!stats.execution.is_zero());
    assert_eq!(w.take_profile(), Default::default());
    rename(&mut w, "last");
    w.submit().unwrap();
    assert!(w.checkpoint(WAIT).unwrap().is_empty());
    assert_eq!(w.take_profile().patch_bytes, 0);
    w.set_profiling(false);
    rename(&mut w, "disabled");
    w.submit().unwrap();
    w.checkpoint(WAIT).unwrap();
    assert_eq!(w.take_profile(), Default::default());
}

pub fn overload(factory: Factory) {
    let mut w = Worker::spawn(
        factory,
        "const n=__rvRef(0); function add(){n.value++}",
        &[Kind::Int],
        vec![0.encode()],
        || {},
    )
    .unwrap();
    w.checkpoint(WAIT).unwrap();
    assert_eq!(
        w.push(
            "add",
            vec![Value::String("x".repeat(MAX_BYTES))],
            Policy::Ordered
        ),
        Err(Error::Busy)
    );
    for _ in 0..MAX_EVENTS {
        w.push("add", vec![], Policy::Ordered).unwrap();
    }
    assert_eq!(w.push("add", vec![], Policy::Ordered), Err(Error::Busy));
    w.submit().unwrap();
    assert_eq!(
        w.checkpoint(WAIT).unwrap()[0].2,
        (MAX_EVENTS as i32).encode()
    );
    w.push("add", vec![], Policy::Ordered).unwrap();
    w.submit().unwrap();
    assert_eq!(
        w.checkpoint(WAIT).unwrap()[0].2,
        (MAX_EVENTS as i32 + 1).encode()
    );
}
#[path = "contract/mixed_cancel.rs"]
pub mod mixed_cancel;
pub fn interruption(factory: Factory) {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut w = Worker::spawn(
        move || {
            let mut engine = factory()?;
            engine.register(
                "entered",
                Box::new(move |_| {
                    tx.send(()).unwrap();
                    Ok(Value::Undefined)
                }),
            )?;
            Ok(engine)
        },
        "function spin(){entered();while(true){}}",
        &[],
        vec![],
        || {},
    )
    .unwrap();
    w.checkpoint(WAIT).unwrap();
    w.set_profiling(true);
    w.push("spin", vec![], Policy::Ordered).unwrap();
    w.submit().unwrap();
    rx.recv_timeout(WAIT).unwrap();
    assert!(w.is_executing());
    assert!(w.poll().unwrap().is_none());
    w.cancel();
    assert!(matches!(w.checkpoint(WAIT),Err(Error::Script(ref s)) if !s.contains("checkpoint")));
    assert!(!w.is_executing());
    assert_eq!(w.push("spin", vec![], Policy::Ordered), Err(Error::Closed));
}

fn projection_contract(engine: &mut dyn ScriptEngine) {
    let source = concat!(
        "(()=>{'use strict';",
        include_str!("../ruvue-compiler/src/setup.js"),
        include_str!("../ruvue-backend-ruvis/src/emit/components.js"),
        r#"
        const input = Array.from({length:100}, (_,i) => ({id:String(i), title:"a"}));
        const model = {items:{value:input}, output:{}};
        let reads = 0;
        const site = {
            id:1, list:"output", key:"id", generation:".version", conditions:[],
            args:{label:{path:".title"}}, types:{label:"string", text:"string", normalized:"string"},
            fields:{text:".text"}, derived:["text"], propDependencies:{text:["label"]},
            setup(api) {
                const label = api.input("label");
                const normalized = api.computed("normalized", () => { reads++; return label.value; });
                api.computed("text", () => normalized.value && normalized.value);
                return {};
            }
        };
        __components(__context(), __references(), k => model[k], {}, [site], {output:"items"});
        function check(n) {
            const stats = globalThis.__rvBindingStats = {evaluated:0, reused:0};
            __rvDerive();
            if (reads !== n) throw Error("Expected one calculation per changed row");
            reads = 0;
            if (stats.evaluated !== n || stats.reused !== input.length - n)
                throw Error("Incorrect projection counts " + JSON.stringify(stats));
            if (!model.output.value.every((r,i) => r.id === input[i].id && r.text === input[i].title))
                throw Error("Stale keyed projection");
        }
        check(100);
        const first = model.output.value;
        check(0);
        if (first !== model.output.value) throw Error("Unchanged list republished");
        for (const n of [1,10,100]) {
            for (let i=0; i<n; i++) input[i].title += "b";
            check(n);
        }
        input.reverse();
        check(0);
        if (model.output.value[99].version !== first[0].version) throw Error("Reordered key remounted");
        input.pop();
        check(0);
        input.push({id:"0", title:"new"});
        check(1);
        if (model.output.value[99].version === first[0].version) throw Error("Stale mount");
        input[0].id = "0";
        let rejected = false;
        try { __rvDerive(); } catch (e) { rejected = /Duplicate component key/.test(e.message); }
        if (!rejected) throw Error("Duplicate key accepted");
        delete globalThis.__rvBindingStats;
        })()
        "#
    );
    engine.eval(source).unwrap();
}
