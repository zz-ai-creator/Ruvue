//! Actual mixed worker, including a script child created by a Rust action.
use super::{Factory, WAIT};
use ruvue_runtime::{
    Error, Kind, Policy, Result, ScriptEngine, Value, Worker,
    native_view::{Component, Emissions, NativeView, ScriptRoot},
    tasks::TaskPort,
    view::{Event, Expr, Plan, Scalar, Site, Slot, Type},
};
use std::{cell::RefCell, sync::mpsc};

type Build = Box<dyn FnOnce() -> Result<Box<dyn ScriptEngine>>>;
thread_local! {
    static BUILD: RefCell<Option<Build>> = const { RefCell::new(None) };
}

struct Root(bool);
impl Component for Root {
    fn read(&self, _: usize) -> Result<Scalar> {
        Ok(Scalar::Bool(self.0))
    }
    fn write(&mut self, _: usize, _: Scalar) -> Result<()> {
        unreachable!()
    }
    fn write_row(&mut self, _: usize, _: &[(usize, usize)], _: Scalar) -> Result<()> {
        unreachable!()
    }
    fn call(&mut self, _: &str, _: &[Scalar]) -> Result<Emissions> {
        self.0 = !self.0;
        Ok(vec![])
    }
    fn update(&mut self, _: &[Scalar]) -> Result<()> {
        Ok(())
    }
}
fn child(props: &[Scalar]) -> Result<Box<dyn Component>> {
    ScriptRoot::create(
        || BUILD.take().unwrap()(),
        r#"
        entered();
        const end = Date.now()+2000;
        while (Date.now()<end) {}
        throw Error("missed cancellation");
    "#,
        1,
        &[],
        props,
        &[],
    )
}
fn failing_child(props: &[Scalar]) -> Result<Box<dyn Component>> {
    ScriptRoot::create(
        || BUILD.take().unwrap()(),
        r#"
        function __rvMount(){return "[[],[[],0],[]]"}
        function __rvDispatch(){
            if (globalThis.stall) stall()
            throw Error("failed after native edit")
        }
        function __rvUnmount(){return "[]"}
        function __rvReleaseInstance(){}
    "#,
        1,
        &[],
        props,
        &[],
    )
}
fn plan() -> &'static Plan {
    static PLAN: std::sync::OnceLock<Plan> = std::sync::OnceLock::new();
    PLAN.get_or_init(|| {
        let mut p = Plan::default();
        for module in 0..2 {
            p.sites.push(Site {
                module,
                identity: module.to_string(),
                keyed: false,
                parent: 0,
                props: vec![],
                context: vec![],
                script_context: vec![],
                script_payloads: Default::default(),
                script_parent: None,
                reference: None,
                depth: 0,
                listeners: Default::default(),
                models: Default::default(),
                local_models: Default::default(),
                model_events: Default::default(),
            });
        }
        p.events.insert(
            "show".into(),
            Event {
                prevent_default: false,
                stop_propagation: false,
                site: 0,
                name: "show".into(),
                args: vec![],
                list: None,
                assign: None,
                next: None,
            },
        );
        p.events.insert(
            "fail".into(),
            Event {
                prevent_default: false,
                stop_propagation: false,
                site: 1,
                name: "fail".into(),
                args: vec![],
                list: None,
                assign: None,
                next: None,
            },
        );
        for mount in [None, Some(1)] {
            p.slots.push(Slot {
                site: 0,
                ty: Type::Bool,
                expr: Expr::Read(0),
                write: None,
                guard: mount.map(|_| 0),
                mount,
                each: None,
            });
        }
        p
    })
}
/// An intermediate native projection was evaluated, but the UI must receive
/// no part of the failed batch. Only a new worker may accept further input.
pub fn rollback(factory: Factory) {
    rollback_after(factory, "failed after native edit")
}

pub fn rollback_after(factory: Factory, expected: &str) {
    fn fresh(factory: Factory) -> Worker {
        let mut worker = Worker::mount(
            move |inputs| {
                BUILD.set(Some(Box::new(factory)));
                static ALWAYS: std::sync::OnceLock<Plan> = std::sync::OnceLock::new();
                let active = ALWAYS.get_or_init(|| {
                    let mut p = plan().clone();
                    p.slots[1].guard = None;
                    p
                });
                NativeView::mount_worker(
                    active,
                    &[|_| Ok(Box::new(Root(false))), failing_child],
                    false,
                    TaskPort::default(),
                    inputs,
                )
            },
            &[Kind::Bool, Kind::Bool],
            vec![Value::Bool(false); 2],
            || {},
        )
        .unwrap();
        worker.checkpoint(WAIT).unwrap();
        while worker.commit_view().unwrap() {
            worker.checkpoint(WAIT).unwrap();
        }
        worker
    }
    let mut worker = fresh(factory);
    let old = worker.instance();
    worker.push("show", vec![], Policy::Ordered).unwrap();
    worker.push("fail", vec![], Policy::Ordered).unwrap();
    worker.submit().unwrap();
    let Err(Error::Script(reason)) = worker.checkpoint(WAIT) else {
        panic!("expected script failure")
    };
    assert!(reason.contains(expected), "{reason}");
    assert!(old.is_closed());
    assert_eq!(worker.submit(), Err(Error::Closed));
    let mut replacement = fresh(factory);
    assert_eq!(
        replacement.push_to(&old, "show", vec![], Policy::Ordered),
        Err(Error::Closed)
    );
    replacement.push("show", vec![], Policy::Ordered).unwrap();
    replacement.submit().unwrap();
    let open = replacement.checkpoint(WAIT).unwrap();
    assert!(
        open.iter()
            .any(|(i, _, v)| *i == 0 && *v == Value::Bool(true))
    );
}

/// A normal removal runs cleanup, while root cancellation must release the
/// engine and its host functions without calling back into a stopped worker.
pub fn repeated_writes(factory: Factory) {
    let setup = include_str!("../../ruvue-compiler/src/setup.js");
    let registry = include_str!("../../ruvue-backend-ruvis/src/emit/script_instances.js")
        .replace("/* @exposed */", "[]")
        .replace(
            "const create =",
            r#"
            links.set(2, new Set()); links.set(3, new Set());
            const observe = __rvtrack(1);
            let writes = 0;
            const write = observe.write;
            observe.write = cell => { writes++; write(cell) };
            const scope = __scope({}, [], [], {n: "int", x: "int"}, false, observe);
            const n = scope.ref("n", 0), x = scope.ref("x", 0);
            const read = () => n.value;
            __rvprojectFields(2, read);
            __rvchanged(1);
            writes = 0;
            for (let i = 0; i < 10000; ++i) {
                n.value++;
                if (n.value !== i + 1) throw Error("lost read");
            }
            let invalid = false;
            try { n.value = 1.5 } catch (e) { invalid = e instanceof TypeError }
            if (!invalid || n.value !== 10000) throw Error("unchecked write");
            if (writes !== 1) throw Error("notifications: " + writes);
            __rvprojectFields(3, read);
            n.value++;
            if (__rvchanged(1).join() !== "2,3") throw Error("new subscriber missed");
            n.value = n.value;
            if (__rvchanged(1).length) throw Error("unchanged value");
            n.value++;
            x.value++;
            n.value++;
            if (__rvchanged(1).join() !== "2,3" || writes !== 4) throw Error("wrong batch");
            __rvprojectFields(2, () => x.value);
            n.value++;
            if (__rvchanged(1).join() !== "3") throw Error("stale subscriber");
            const create ="#,
        );
    factory()
        .unwrap()
        .eval(&format!("{setup}\n{registry}"))
        .unwrap();
}

pub fn cleanup_hooks(factory: Factory) {
    let adapter = include_str!("../../ruvue-backend-ruvis/src/emit/script_root.js")
        .replace("/* @timers */", "const __rvclock = null;")
        .replace("/* @types */", "{}")
        .replace("/* @events */", "[]")
        .replace("/* @references */", "{}")
        .replace("/* @computed */", "[]")
        .replace(
            "/* @setup */",
            r#"
            onUnmounted(() => { log.push(1); throw undefined });
            onUnmounted(() => { log.push(2); throw Error("second") });
            onUnmounted(() => log.push(3));
        "#,
        );
    let source = format!(
        r#"
        const log = [], __scope = () => ({{}}), __rvtrack = () => null;
        const instance = ({adapter})([], {{}}, 1, null, {{
            close() {{ log.push(4); throw Error("close") }}
        }});
        try {{ instance.unmount() }} catch (error) {{ log.push(error === undefined ? 5 : 0) }}
        log.join(",")
    "#
    );
    assert_eq!(
        factory().unwrap().eval(&source).unwrap(),
        Value::String("1,2,3,4,5".into())
    );
}

pub fn release(factory: Factory) {
    // Rejecting the first snapshot leaves an allocated JS instance. Dropping
    // it must never dispose a native resource with the same numeric handle.
    let (tx, monitor) = mpsc::channel();
    BUILD.set(Some(Box::new(move || {
        let mut engine = factory()?;
        engine.register(
            "notify",
            Box::new(move |args| {
                tx.send(args[0].clone()).unwrap();
                Ok(Value::Undefined)
            }),
        )?;
        Ok(engine)
    })));
    let mut invalid = ScriptRoot::create(
        || BUILD.take().unwrap()(),
        r#"
        function __rvMount() { return "malformed" }
        function __rvRelease(id) { notify(-id) }
        function __rvReleaseInstance(id) { notify(id) }
        "#,
        1,
        &[],
        &[],
        &[],
    )
    .unwrap();
    let mut session = None;
    assert!(matches!(
        invalid.bind_script(
            &mut session,
            &mut None,
            &Default::default(),
            None,
            &[],
            None
        ),
        Err(Error::Type(_))
    ));
    drop(invalid);
    assert_eq!(monitor.try_recv().unwrap(), Value::Number(1.0));
    assert!(monitor.try_recv().is_err());
    drop(session);

    fn tracked(props: &[Scalar]) -> Result<Box<dyn Component>> {
        ScriptRoot::create(
            || BUILD.take().unwrap()(),
            r#"
            const active = new Set()
            function __rvMount(id) {
                if (active.size) throw Error("Previous child still active")
                active.add(id)
                notify(id)
                return "[[],[[],0],[]]"
            }
            function __rvUnmount(id) {
                if (!active.delete(id)) throw Error("Unknown child")
                notify(-id)
                return "[]"
            }
            function __rvReleaseInstance(id) { notify(0) }
            function __rvDispatch() { return "[[],[[],0],[]]" }
            "#,
            1,
            &[],
            props,
            &[],
        )
    }
    fn settle(worker: &mut Worker) {
        worker.checkpoint(WAIT).unwrap();
        while worker.commit_view().unwrap() {
            worker.checkpoint(WAIT).unwrap();
        }
    }
    let (notice, rx) = mpsc::channel();
    let mut worker = Worker::mount(
        move |inputs| {
            BUILD.set(Some(Box::new(move || {
                let mut engine = factory()?;
                engine.register(
                    "notify",
                    Box::new(move |args| {
                        notice.send(args[0].clone()).unwrap();
                        Ok(Value::Undefined)
                    }),
                )?;
                Ok(engine)
            })));
            NativeView::mount_worker(
                plan(),
                &[|_| Ok(Box::new(Root(true))), tracked],
                false,
                TaskPort::default(),
                inputs,
            )
        },
        &[Kind::Bool, Kind::Bool],
        vec![Value::Bool(false); 2],
        || {},
    )
    .unwrap();
    settle(&mut worker);
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), Value::Number(1.0));
    for expected in [-1.0, 2.0] {
        worker.push("show", vec![], Policy::Ordered).unwrap();
        worker.submit().unwrap();
        settle(&mut worker);
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), Value::Number(expected));
    }
    let old = worker.instance();
    drop(worker);
    assert!(old.is_closed());
    // The only sender belongs to the registered host function.
    assert_eq!(
        rx.recv_timeout(WAIT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

pub fn run(factory: Factory) {
    for eager in [true, false] {
        for before_registration in [true, false] {
            let (notice, rx) = mpsc::channel();
            let (resume, wait) = mpsc::channel();
            let mut worker = Worker::mount(
                move |inputs| {
                    BUILD.set(Some(Box::new(move || {
                        let mut engine = factory()?;
                        if before_registration {
                            notice.send("created").unwrap();
                            wait.recv_timeout(WAIT).unwrap();
                        }
                        engine.register(
                            "entered",
                            Box::new(move |_| {
                                notice.send("entered").unwrap();
                                Ok(Value::Undefined)
                            }),
                        )?;
                        Ok(engine)
                    })));
                    let factories: &'static [ruvue_runtime::native_view::Factory] = if eager {
                        &[|_| Ok(Box::new(Root(true))), child]
                    } else {
                        &[|_| Ok(Box::new(Root(false))), child]
                    };
                    NativeView::mount_worker(plan(), factories, false, TaskPort::default(), inputs)
                },
                &[Kind::Bool, Kind::Bool],
                vec![Value::Bool(false); 2],
                || {},
            )
            .unwrap();
            if !eager {
                worker.checkpoint(WAIT).unwrap();
                assert!(rx.try_recv().is_err());
                worker.push("show", vec![], Policy::Ordered).unwrap();
                worker.submit().unwrap();
            }
            let signal = rx.recv_timeout(WAIT).unwrap();
            worker.cancel();
            if before_registration {
                assert_eq!(signal, "created");
                resume.send(()).unwrap();
                assert_eq!(worker.checkpoint(WAIT), Err(Error::Closed));
                assert!(rx.try_recv().is_err());
            } else {
                assert_eq!(signal, "entered");
                let Err(Error::Script(message)) = worker.checkpoint(WAIT) else {
                    panic!("expected interrupted script")
                };
                assert!(
                    message.contains("interrupted") || message.contains("terminated"),
                    "{message}"
                );
            }
            assert_eq!(
                worker.push("show", vec![], Policy::Ordered),
                Err(Error::Closed)
            );
        }
    }
}
