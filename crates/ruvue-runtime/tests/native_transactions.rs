//! Native Rust instances, queued before a UI publication. No VM or renderer.
use ruvue_runtime::{
    Error, Kind, MAX_BYTES, Policy, Result, Value, Worker,
    native_view::{Component, Emissions, NativeView},
    tasks::{TaskPort, Tasks},
    view::*,
};
use std::time::Duration;
const WAIT: Duration = Duration::from_secs(5);

#[test]
fn callbacks_run_only_after_ack_and_repeated_publication_is_bounded() {
    use ruvue_runtime::{Behavior, Patch};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Cycle(Arc<AtomicUsize>);
    impl Behavior for Cycle {
        fn pending_commit(&self) -> bool {
            true
        }
        fn after_commit(&mut self) -> Result<()> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn settle(&mut self) -> Result<Patch> {
            Ok(Patch::default())
        }
        fn action(&mut self, _: &str, _: &[Value]) -> Result<()> {
            unreachable!()
        }
    }
    let count = Arc::new(AtomicUsize::new(0));
    let shared = count.clone();
    let mut worker = Worker::mount(
        move |_| Ok((Cycle(shared), Patch::default())),
        &[],
        vec![],
        || {},
    )
    .unwrap();
    worker.checkpoint(WAIT).unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 0);
    for round in 1..=64 {
        assert!(worker.pending_commit());
        assert!(matches!(worker.submit(), Err(Error::Busy)));
        assert!(worker.commit_view().unwrap());
        assert!(!worker.commit_view().unwrap());
        worker.checkpoint(WAIT).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), round);
    }
    assert!(matches!(worker.commit_view(), Err(Error::Script(_))));
    assert_eq!(count.load(Ordering::SeqCst), 64);
}

#[derive(Default)]
struct State {
    signals: Option<std::sync::Arc<Signals>>,
    trace_name: Option<&'static str>,
    tasks: Option<Tasks<String>>,
    value: String,
    items: Vec<String>,
    titles: bool,
    hidden: bool,
}
thread_local! {
    static TRACE:std::cell::RefCell<Vec<(&'static str,&'static str)>>=const { std::cell::RefCell::new(Vec::new()) };
}
impl State {
    fn log(&self, event: &'static str) {
        if let Some(name) = self.trace_name {
            TRACE.with_borrow_mut(|t| t.push((name, event)));
        }
    }
}
impl Component for State {
    fn sparse_rows(
        &self,
        field: usize,
        key: usize,
        previous: &mut dyn ExactSizeIterator<Item = &[Scalar]>,
    ) -> Option<Vec<usize>> {
        if !self.titles || field != 2 || key != 0 || previous.len() != self.items.len() {
            return None;
        }
        let mut changes = Vec::new();
        for (i, (key, row)) in self.items.iter().zip(previous).enumerate() {
            if !matches!(row.first(),Some(Scalar::String(k)) if k==key) {
                return None;
            }
            let title = if key == "a" { &self.value } else { key };
            if !matches!(row.get(1),Some(Scalar::String(old)) if old==title) {
                changes.push(i);
            }
        }
        Some(changes)
    }
    fn window_rows(
        &self,
        field: usize,
        _key: usize,
        range: std::ops::Range<usize>,
        _validate: bool,
    ) -> Result<Option<(usize, Scalar)>> {
        if !self.titles || field != 2 {
            return Ok(None);
        }
        let Scalar::Rows(rows) = self.read(field)? else {
            unreachable!()
        };
        Ok(Some((rows.len(), Scalar::Rows(rows[range].into()))))
    }
    fn has_hooks(&self) -> bool {
        self.trace_name.is_some()
    }
    fn mounted(&mut self) -> Result<()> {
        self.log("mounted");
        Ok(())
    }
    fn props_changed(&mut self) -> Result<()> {
        self.log("changed");
        Ok(())
    }
    fn detach_tasks(&mut self) {
        self.tasks.take();
        self.log("detach");
    }
    fn unmounted(&mut self) -> Result<()> {
        self.log("unmounted");
        if self.trace_name == Some("failing") {
            return Err(Error::Script("intentional unload failure".into()));
        }
        Ok(())
    }
    fn attach_tasks(&mut self, port: &TaskPort, owner: &(String, String)) {
        self.tasks = Some(Tasks::attach(port, owner));
    }
    fn deliver_task(&mut self, id: usize, clock: bool) -> bool {
        self.tasks
            .as_mut()
            .unwrap()
            .deliver(&mut self.value, id, clock)
    }
    fn is_getter(&self, i: usize) -> bool {
        i == 0 || self.signals.is_some()
    }
    fn read(&self, i: usize) -> Result<Scalar> {
        if let Some(s) = &self.signals {
            return Ok(Scalar::String(if i == 0 {
                if s.select.get() {
                    s.right.get()
                } else {
                    s.left.get()
                }
            } else {
                s.other.get()
            }));
        }
        Ok(match i {
            0 => Scalar::String(self.value.clone()),
            1 => Scalar::Bool(!self.hidden),
            2 => Scalar::Rows(
                self.items
                    .iter()
                    .map(|s| {
                        let mut cols = vec![Scalar::String(s.clone())];
                        if self.titles {
                            cols.push(Scalar::String(if s == "a" {
                                self.value.clone()
                            } else {
                                s.clone()
                            }));
                        }
                        cols
                    })
                    .collect(),
            ),
            _ => return Err(Error::Closed),
        })
    }
    fn update(&mut self, _: &[Scalar]) -> Result<()> {
        Ok(())
    }
    fn write(&mut self, _: usize, v: Scalar) -> Result<()> {
        self.value = v.text().to_uppercase();
        Ok(())
    }
    fn write_row(&mut self, _: usize, _: &[(usize, usize)], _: Scalar) -> Result<()> {
        unreachable!()
    }
    fn call(&mut self, name: &str, args: &[Scalar]) -> Result<Emissions> {
        match name {
            "start" => self
                .tasks
                .as_mut()
                .unwrap()
                .latest(
                    "load",
                    None,
                    |_| "loaded".to_owned(),
                    |s, result| *s = result.unwrap(),
                )
                .unwrap(),
            "remove" => self.items.retain(|v| v != "a"),
            "add" => self.items.push("a".into()),
            "reverse" => self.items.reverse(),
            "batch" => self
                .items
                .extend((self.items.len()..self.items.len() + 5000).map(|i| i.to_string())),
            "hide" => self.hidden = true,
            "show" => self.hidden = false,
            "mark" => TRACE.with_borrow_mut(|t| t.push(("listener", "called"))),
            "burst" => return Ok(vec![("tick".into(), vec![]); 2]),
            "fan" => {
                return Ok(vec![
                    ("done".into(), vec![]);
                    ruvue_runtime::MAX_EVENTS / 2 - 1
                ]);
            }
            "overflow" => return Ok(vec![("done".into(), vec![]); ruvue_runtime::MAX_EVENTS / 2]),
            "inc" => self.value.push('x'),
            "index" => self.value = args[0].clone().text(),
            "edit" => self.value = args[0].clone().text(),
            _ => unreachable!(),
        }
        Ok(vec![])
    }
}
fn create(_: &[Scalar], _: &ruvue_runtime::app::Host) -> Result<Box<dyn Component>> {
    Ok(Box::new(State {
        items: vec!["a".into(), "b".into()],
        ..State::default()
    }))
}
#[test]
fn lifecycle_waits_for_commit_and_preserves_the_live_tree_on_rollback() {
    use ruvue_runtime::Behavior;
    fn traced(name: &'static str) -> Result<Box<dyn Component>> {
        Ok(Box::new(State {
            trace_name: Some(name),
            ..Default::default()
        }))
    }
    fn take() -> Vec<(&'static str, &'static str)> {
        TRACE.with_borrow_mut(std::mem::take)
    }
    fn tree(seed: i32, child: &str) -> &'static Plan {
        let mut p = plan();
        p.sites.truncate(2);
        p.sites[1].identity = format!("root/{child}");
        p.sites[1].props = vec![Expr::Const(Scalar::Int(seed))];
        p.slots.truncate(3);
        p.events.clear();
        Box::leak(Box::new(p))
    }
    let (mut view, _) = NativeView::mount(
        tree(0, "fixed"),
        &[|_, _| traced("root"), |_, _| traced("child")],
    )
    .unwrap();
    assert!(view.pending_commit());
    assert!(take().is_empty());
    view.after_commit().unwrap();
    assert_eq!(take(), [("child", "mounted"), ("root", "mounted")]);
    view.settle().unwrap();
    assert!(!view.pending_commit());
    view.reproject(tree(1, "fixed")).unwrap();
    view.finish_reproject(false).unwrap();
    assert!(!view.pending_commit());
    view.after_commit().unwrap();
    assert!(take().is_empty());
    view.reproject(tree(2, "fixed")).unwrap();
    view.finish_reproject(true).unwrap();
    assert!(take().is_empty());
    view.after_commit().unwrap();
    assert_eq!(take(), [("child", "changed")]);
    view.reproject(tree(3, "other")).unwrap();
    view.finish_reproject(false).unwrap();
    view.after_commit().unwrap();
    assert_eq!(take(), [("child", "detach")]);
    view.unmount();
    view.unmount();
    assert_eq!(
        take(),
        [
            ("child", "detach"),
            ("child", "unmounted"),
            ("root", "detach"),
            ("root", "unmounted")
        ]
    );
}
#[test]
fn failing_child_cleanup_does_not_skip_parent_teardown() {
    use ruvue_runtime::Behavior;
    let mut p = plan();
    p.sites.truncate(2);
    p.slots.truncate(3);
    p.events.clear();
    TRACE.with_borrow_mut(Vec::clear);
    let (mut view, _) = NativeView::mount(
        Box::leak(Box::new(p)),
        &[
            |_, _| {
                Ok(Box::new(State {
                    trace_name: Some("root"),
                    ..State::default()
                }))
            },
            |_, _| {
                Ok(Box::new(State {
                    trace_name: Some("failing"),
                    ..State::default()
                }))
            },
        ],
    )
    .unwrap();
    view.after_commit().unwrap();
    TRACE.with_borrow_mut(Vec::clear);
    view.unmount();
    view.unmount();
    assert_eq!(
        TRACE.with_borrow_mut(std::mem::take),
        [
            ("failing", "detach"),
            ("failing", "unmounted"),
            ("root", "detach"),
            ("root", "unmounted"),
        ]
    );
}
fn slot(site: usize, ty: Type, expr: Expr) -> Slot {
    Slot {
        site,
        ty,
        expr,
        guard: None,
        mount: None,
        write: None,
        each: None,
    }
}
fn plan() -> Plan {
    let mut p = Plan::default();
    for (module, name) in [(0, "root"), (1, "root/1:key=fixed"), (2, "root/2:0")] {
        p.sites.push(Site {
            module,
            identity: name.into(),
            keyed: module != 2,
            parent: 0,
            props: vec![],
            context: vec![],
            reference: None,
            models: Default::default(),
            listeners: Default::default(),
            model_events: Default::default(),
            local_models: Default::default(),
            depth: usize::from(module == 2),
        });
    }
    let mut mount = slot(0, Type::Bool, Expr::Const(Scalar::Bool(true)));
    mount.mount = Some(1);
    mount.guard = Some(0);
    let mut input = slot(1, Type::String, Expr::Read(0));
    input.guard = Some(0);
    input.write = Some(Target::Field(0));
    let mut list = slot(0, Type::String, Expr::Const(Scalar::String(String::new())));
    let mut cell = mount.clone();
    cell.mount = Some(2);
    cell.guard = None;
    list.each = Some(Each {
        source: ListSource::Field(2),
        key: 0,
        parent: None,
        parent_guard: None,
        offset: 0,
        columns: vec![cell, slot(2, Type::String, Expr::Read(0))],
    });
    p.slots = vec![
        slot(0, Type::Bool, Expr::Read(1)),
        mount,
        input,
        list,
        slot(0, Type::String, Expr::Read(0)),
    ];
    for (name, site, action) in [
        ("remove", 0, "remove"),
        ("add", 0, "add"),
        ("reverse", 0, "reverse"),
        ("batch", 0, "batch"),
        ("hide", 0, "hide"),
        ("show", 0, "show"),
        ("inc", 1, "inc"),
        ("row", 2, "inc"),
        ("index", 0, "index"),
        ("edit", 2, "edit"),
    ] {
        let list = matches!(name, "row" | "index" | "edit").then_some(3);
        let args = match name {
            "index" => vec![Expr::Local(1, Type::Int)],
            "edit" => vec![Expr::Local(2, Type::String)],
            _ => vec![],
        };
        p.events.insert(
            name.into(),
            Event {
                prevent_default: false,
                stop_propagation: false,
                site,
                list,
                name: action.into(),
                args,
                assign: None,
                next: None,
            },
        );
    }
    p
}
const TYPES: &[Kind] = &[
    Kind::Bool,
    Kind::Bool,
    Kind::String,
    Kind::String,
    Kind::String,
];
#[test]
fn once_is_consumed_per_component_event_even_within_one_emission_batch() {
    use ruvue_runtime::Behavior;
    let mut p = plan();
    p.events.get_mut("inc").unwrap().name = "burst".into();
    p.events.get_mut("hide").unwrap().name = "mark".into();
    let site = &mut p.sites[1];
    site.model_events.insert("change".into(), 0);
    for name in ["tick.once", "change.once"] {
        site.listeners.insert(name.into(), "hide".into());
    }
    let (mut view, _) =
        NativeView::mount(Box::leak(Box::new(p)), &[create, create, create]).unwrap();
    TRACE.with_borrow_mut(Vec::clear);
    for value in ["first", "second"] {
        view.action("inc", &[]).unwrap();
        view.edit(2, &text(value)).unwrap();
    }
    assert_eq!(
        TRACE.with_borrow_mut(std::mem::take),
        [("listener", "called"); 2]
    );
}

#[test]
fn nested_emissions_share_one_budget_per_input() {
    use ruvue_runtime::Behavior;
    for listener in ["fan", "overflow"] {
        let mut p = plan();
        p.events.get_mut("inc").unwrap().name = "burst".into();
        p.events.get_mut("hide").unwrap().name = listener.into();
        p.sites[1].listeners.insert("tick".into(), "hide".into());
        p.sites[1].model_events.insert("change".into(), 0);
        p.sites[1].listeners.insert("change".into(), "hide".into());
        let (mut view, _) =
            NativeView::mount(Box::leak(Box::new(p)), &[create, create, create]).unwrap();
        for _ in 0..2 {
            let result = view.action("inc", &[]);
            if listener == "fan" {
                result.unwrap();
                // A separately delivered model edit may invoke a listener before the next action.
                view.edit(2, &text("fresh")).unwrap();
            } else {
                assert!(
                    matches!(result, Err(Error::Type(ref msg)) if msg.contains("event limit exceeded")),
                    "{result:?}"
                );
            }
        }
    }
}
fn mount() -> Worker {
    mount_with(plan())
}
fn mount_with(plan: Plan) -> Worker {
    mount_mode(plan, false)
}
fn mount_mode(plan: Plan, deltas: bool) -> Worker {
    let plan = Box::leak(Box::new(plan));
    let mut w = Worker::mount(
        move |_| {
            if deltas {
                NativeView::mount_host(plan, &[create, create, create], false)
            } else {
                NativeView::mount(plan, &[create, create, create])
            }
        },
        TYPES,
        vec![
            Value::Bool(false),
            Value::Bool(false),
            text(""),
            text(""),
            text(""),
        ],
        || {},
    )
    .unwrap();
    w.checkpoint(WAIT).unwrap();
    w.set_profiling(true);
    w
}
fn text(s: &str) -> Value {
    Value::String(s.into())
}
fn queue(w: &mut Worker, name: &'static str) {
    w.push(name, vec![text("1:a")], Policy::Ordered).unwrap()
}
fn flush(w: &mut Worker) -> Vec<(usize, u64, Value)> {
    w.submit().unwrap();
    w.checkpoint(WAIT).unwrap()
}
fn entry(output: &[(usize, u64, Value)], index: usize) -> &Value {
    &output.iter().find(|x| x.0 == index).unwrap().2
}

#[test]
fn sibling_edits_reuse_the_other_instances_and_their_routes() {
    let mut w = mount();
    queue(&mut w, "inc");
    assert_eq!(entry(&flush(&mut w), 2), &text("x"));
    let work = w.take_profile().native;
    assert_eq!((work.getters, work.rows, work.instance_visits), (1, 0, 1));
    assert_eq!(work.updates, 0);
    queue(&mut w, "row");
    assert!(matches!(entry(&flush(&mut w),3),Value::String(s) if s.contains('x')));
    let work = w.take_profile().native;
    assert_eq!(
        (work.getters, work.updates, work.rows, work.reused_rows),
        (1, 0, 1, 1)
    );
    queue(&mut w, "inc");
    assert_eq!(entry(&flush(&mut w), 2), &text("xx"));
    assert_eq!(w.take_profile().native.rows, 0);
}

#[test]
fn completions_are_scoped_across_worker_windows_remounts_and_reload_decisions() {
    fn window() -> (Worker, TaskPort) {
        let mut p = plan();
        p.events.get_mut("row").unwrap().name = "start".into();
        let port = TaskPort::default();
        let owner = port.clone();
        let mut worker = Worker::mount(
            move |_| {
                NativeView::mount_with_tasks(
                    Box::leak(Box::new(p)),
                    &[create, create, create],
                    false,
                    owner,
                )
            },
            TYPES,
            vec![
                Value::Bool(false),
                Value::Bool(false),
                text(""),
                text(""),
                text(""),
            ],
            || {},
        )
        .unwrap();
        worker.checkpoint(WAIT).unwrap();
        (worker, port)
    }
    fn start(w: &mut Worker, p: &TaskPort) -> Value {
        queue(w, "row");
        flush(w);
        Value::Number(
            p.next(Some(std::time::Instant::now() + WAIT))
                .unwrap()
                .unwrap() as f64,
        )
    }
    fn deliver(w: &mut Worker, id: Value) -> Vec<(usize, u64, Value)> {
        w.push("__rvTaskReady", vec![id], Policy::Ordered).unwrap();
        flush(w)
    }
    let (mut a, pa) = window();
    let (mut b, pb) = window();
    let old = start(&mut a, &pa);
    let live = start(&mut b, &pb);
    assert_eq!(old, live);
    queue(&mut a, "remove");
    queue(&mut a, "add");
    flush(&mut a);
    assert!(deliver(&mut a, old).is_empty());
    queue(&mut b, "reverse");
    flush(&mut b);
    let mut candidate = plan();
    candidate.sites[2].identity = "new-component".into();
    let candidate = Box::leak(Box::new(candidate));
    assert!(
        b.try_reproject(candidate, TYPES, |_| Err(Error::Busy))
            .is_err()
    );
    let output = deliver(&mut b, live);
    assert!(matches!(entry(&output,3),Value::String(s) if s.contains("loaded")));
    let pending = start(&mut a, &pa);
    a.reproject(candidate, TYPES).unwrap();
    assert!(deliver(&mut a, pending).is_empty());
}

#[test]
fn deltas_span_a_whole_batch_and_keep_their_base_after_rejected_reload() {
    use ruvue_runtime::{Behavior, Patch, native_view::lists};
    fn raw(patch: &Patch) -> &str {
        match &patch.entries.iter().find(|(i, _)| *i == 3).unwrap().1 {
            Value::String(s) => s,
            _ => panic!("Expected a table"),
        }
    }
    let mut view = plan();
    let each = view.slots[3].each.as_mut().unwrap();
    each.columns.push(slot(
        0,
        Type::String,
        Expr::Const(Scalar::String("wide".repeat(100))),
    ));
    let (mut native, initial) =
        NativeView::mount_host(Box::leak(Box::new(view)), &[create, create, create], false)
            .unwrap();
    let mut rows = serde_json::from_str(raw(&initial)).unwrap();
    let mut revision = 0;
    native.action("row", &[text("1:a")]).unwrap();
    assert!(
        native
            .settle_intermediate()
            .unwrap()
            .entries
            .iter()
            .all(|(i, _)| *i != 3)
    );
    native.action("row", &[text("1:b")]).unwrap();
    let first = native.settle().unwrap();
    assert_eq!(
        lists::apply(raw(&first), &mut revision, &mut rows).unwrap(),
        Some(vec![0, 1])
    );
    assert_eq!((rows[0]["v1"].as_str(), rows[1]["v1"].as_str()), ("x", "x"));
    native.reproject(Box::leak(Box::new(plan()))).unwrap();
    native.finish_reproject(false).unwrap();
    native.action("row", &[text("1:b")]).unwrap();
    let second = native.settle().unwrap();
    assert_eq!(
        lists::apply(raw(&second), &mut revision, &mut rows).unwrap(),
        Some(vec![1])
    );
    assert_eq!(rows[1]["v1"], "xx");
    native.action("reverse", &[]).unwrap();
    native.settle_intermediate().unwrap();
    native.action("reverse", &[]).unwrap();
    assert!(
        native
            .settle()
            .unwrap()
            .entries
            .iter()
            .all(|(i, _)| *i != 3)
    );
}
#[test]
fn same_batch_reinsertion_is_visible_to_the_native_scene() {
    use ruvue_runtime::{Behavior, Patch, native_view::lists};
    fn raw(patch: &Patch) -> &str {
        match &patch.entries.iter().find(|(i, _)| *i == 3).unwrap().1 {
            Value::String(value) => value,
            _ => panic!("Expected a table"),
        }
    }
    let plan = Box::leak(Box::new(plan()));
    for host in [None, Some(false), Some(true)] {
        let (mut native, _) = match host {
            None => NativeView::mount(plan, &[create, create, create]),
            Some(full) => NativeView::mount_host(plan, &[create, create, create], full),
        }
        .unwrap();
        native.action("remove", &[]).unwrap();
        native.settle_intermediate().unwrap();
        native.action("add", &[]).unwrap();
        let patch = native.settle().unwrap();
        let mut rows: Vec<std::collections::BTreeMap<String, String>> =
            serde_json::from_str(raw(&patch)).unwrap();
        if host.is_none() {
            assert!(rows.iter().all(|r| !r.contains_key("rvEpoch")));
            continue;
        }
        let epoch = rows.iter().find(|r| r["rvKey"] == "1:a").unwrap()["rvEpoch"].clone();
        assert!(epoch.parse::<u64>().unwrap() > 0);
        assert!(
            rows.iter()
                .filter(|r| r["rvKey"] != "1:a")
                .all(|r| !r.contains_key("rvEpoch"))
        );
        native.action("reverse", &[]).unwrap();
        let next = native.settle().unwrap();
        if raw(&next).starts_with('{') {
            assert_eq!(lists::apply(raw(&next), &mut 0, &mut rows).unwrap(), None);
        } else {
            rows = serde_json::from_str(raw(&next)).unwrap();
        }
        assert_eq!(
            rows.iter().find(|r| r["rvKey"] == "1:a").unwrap()["rvEpoch"],
            epoch
        );
    }
}

#[test]
fn reorder_resolves_current_index_but_reinsertion_drops_old_click_edit_and_delivery() {
    let mut w = mount();
    let old = w.instance();
    for name in ["row", "reverse", "row", "index"] {
        queue(&mut w, name);
    }
    let p = flush(&mut w);
    assert_eq!(entry(&p, 4), &text("1"));
    assert!(matches!(entry(&p,3),Value::String(s) if s.contains("xx")));
    assert!(w.take_profile().native.getters > 0);
    for name in ["remove", "add", "row"] {
        queue(&mut w, name);
    }
    w.push(
        "__rvEditorInput",
        vec![text("edit"), text("1:a"), text(""), text("late")],
        Policy::Ordered,
    )
    .unwrap();
    let p = flush(&mut w);
    assert!(matches!(entry(&p,3),Value::String(s) if !s.contains("late") && !s.contains('x')));
    w.push_to(&old, "row", vec![text("1:a")], Policy::Ordered)
        .unwrap();
    assert!(flush(&mut w).is_empty());
    queue(&mut w, "row");
    assert!(matches!(entry(&flush(&mut w),3),Value::String(s) if s.contains('x')));
}
#[test]
fn remount_in_one_batch_skips_old_scalar_input_and_click() {
    let mut w = mount();
    for name in ["inc", "hide", "show", "inc"] {
        queue(&mut w, name);
    }
    w.edit(2, text("late")).unwrap();
    queue(&mut w, "__rvEdited");
    assert_eq!(entry(&flush(&mut w), 2), &text(""));
    queue(&mut w, "inc");
    assert_eq!(entry(&flush(&mut w), 2), &text("x"));
}
#[test]
fn newer_input_supersedes_an_inflight_correction() {
    let mut w = mount();
    w.edit(2, text("a")).unwrap();
    queue(&mut w, "__rvEdited");
    w.submit().unwrap();
    w.edit(2, text("ab")).unwrap();
    queue(&mut w, "__rvEdited");
    assert!(w.checkpoint(WAIT).unwrap().is_empty());
    assert_eq!(flush(&mut w), vec![(2, 2, text("AB"))]);
}

#[test]
fn edit_preserves_observed_origin_even_if_publication_arrives_before_push() {
    let mut w = mount();
    queue(&mut w, "hide");
    queue(&mut w, "show");
    w.submit().unwrap();
    w.edit(2, text("stale")).unwrap();
    w.checkpoint(WAIT).unwrap();
    queue(&mut w, "__rvEdited");
    assert_eq!(entry(&flush(&mut w), 2), &text(""));
}

#[test]
fn unkeyed_ambiguous_siblings_are_staged_until_ui_acceptance() {
    let mut w = mount();
    let make = || {
        let mut next = plan();
        next.sites[1].keyed = false;
        let mut extra = next.sites[1].clone();
        extra.identity = "root/1:1".into();
        next.sites.push(extra);
        Box::leak(Box::new(next))
    };
    queue(&mut w, "inc");
    flush(&mut w);
    w.try_reproject(make(), TYPES, |p| {
        assert_eq!(entry(p, 2), &text(""));
        Err(Error::Closed)
    })
    .unwrap_err();
    queue(&mut w, "inc");
    assert_eq!(entry(&flush(&mut w), 2), &text("xx"));
    let result = w.reproject(make(), TYPES).unwrap();
    assert_eq!(entry(&result, 2), &text(""));
}
#[test]
fn failed_output_and_ui_validation_keep_the_old_private_instance_and_handlers() {
    let mut w = mount();
    queue(&mut w, "inc");
    flush(&mut w);
    let old = w.instance();
    for size in [MAX_BYTES, 2] {
        let mut candidate = plan();
        candidate.slots = vec![slot(
            0,
            Type::String,
            Expr::Const(Scalar::String("a".repeat(size))),
        )];
        let e = w
            .try_reproject(Box::leak(Box::new(candidate)), &[Kind::String], |_| {
                Err(Error::Closed)
            })
            .unwrap_err();
        assert_eq!(
            e,
            if size == MAX_BYTES {
                Error::Busy
            } else {
                Error::Closed
            }
        );
    }
    w.push_to(&old, "inc", vec![], Policy::Ordered).unwrap();
    assert_eq!(entry(&flush(&mut w), 2), &text("xx"));
    let mut changed = plan();
    changed.events.remove("inc");
    let p = w.reproject(Box::leak(Box::new(changed)), TYPES).unwrap();
    assert_eq!(entry(&p, 2), &text("xx"));
    w.push_to(&old, "inc", vec![], Policy::Ordered).unwrap();
    assert!(flush(&mut w).is_empty());
}

#[test]
fn moved_rows_reuse_rendered_cells_but_events_get_the_latest_ordinal() {
    let mut w = mount();
    queue(&mut w, "reverse");
    flush(&mut w);
    let p = w.take_profile().native;
    assert_eq!(
        (
            p.rows,
            p.reused_rows,
            p.moved_rows,
            p.inserted_rows,
            p.removed_rows
        ),
        (0, 2, 2, 0, 0)
    );
    queue(&mut w, "index");
    assert_eq!(entry(&flush(&mut w), 4), &text("1"));
    w.take_profile();
    queue(&mut w, "remove");
    flush(&mut w);
    assert_eq!(w.take_profile().native.removed_rows, 1);
    queue(&mut w, "add");
    flush(&mut w);
    assert_eq!(w.take_profile().native.inserted_rows, 1);
}

#[test]
fn moves_recompute_columns_that_interpolate_the_index() {
    let mut p = plan();
    let each = p.slots[3].each.as_mut().unwrap();
    each.columns.push(slot(
        0,
        Type::String,
        Expr::Text(vec![Expr::Local(1, Type::Int)]),
    ));
    let mut w = mount_with(p);
    queue(&mut w, "reverse");
    let out = flush(&mut w);
    let p = w.take_profile().native;
    assert_eq!((p.rows, p.reused_rows, p.moved_rows), (2, 0, 2));
    assert!(matches!(entry(&out,3), Value::String(value) if value.contains("v2")));
    queue(&mut w, "index");
    assert_eq!(entry(&flush(&mut w), 4), &text("1"));
    queue(&mut w, "reverse");
    flush(&mut w);
    queue(&mut w, "index");
    assert_eq!(entry(&flush(&mut w), 4), &text("0"));
}

#[test]
fn batch_append_and_reverse_reuse_keyed_output() {
    batch_reverse(2, false);
    batch_reverse(2, true);
}

#[test]
#[ignore = "100k rows in 20 published batches"]
fn hundred_thousand_row_reorder() {
    batch_reverse(20, false);
    batch_reverse(20, true);
}

fn batch_reverse(batches: usize, deltas: bool) {
    let mut p = plan();
    let each = p.slots[3].each.as_mut().unwrap();
    each.columns = vec![slot(0, Type::String, Expr::Local(0, Type::String))];
    let mut w = mount_mode(p, deltas);
    for retained in (0..batches).map(|i| 2 + i * 5000) {
        queue(&mut w, "batch");
        flush(&mut w);
        let p = w.take_profile().native;
        assert_eq!(
            (
                p.inserted_rows,
                p.moved_rows,
                p.removed_rows,
                p.rows,
                p.reused_rows
            ),
            (5000, 0, 0, 5000, retained)
        );
    }
    queue(&mut w, "reverse");
    flush(&mut w);
    let p = w.take_profile().native;
    assert_eq!(
        (
            p.inserted_rows,
            p.moved_rows,
            p.removed_rows,
            p.rows,
            p.reused_rows
        ),
        (0, batches * 5000 + 2, 0, 0, batches * 5000 + 2)
    );
    queue(&mut w, "index");
    assert_eq!(
        entry(&flush(&mut w), 4),
        &text(&(batches * 5000 + 1).to_string())
    );
}

#[test]
fn submission_count_tracks_inflight_coalesced_batches_across_profile_drains() {
    let mut w = mount();
    assert_eq!(w.profiled_submissions(), 0);
    queue(&mut w, "inc");
    queue(&mut w, "inc");
    w.submit().unwrap();
    w.submit().unwrap();
    assert_eq!(w.profiled_submissions(), 1);
    assert_eq!(w.take_profile().batches, 0);
    w.set_profiling(false);
    w.checkpoint(WAIT).unwrap();
    let p = w.take_profile();
    assert_eq!((p.batches, p.events), (1, 2));
    queue(&mut w, "inc");
    flush(&mut w);
    assert_eq!(w.take_profile().batches, 0);
    assert_eq!(w.profiled_submissions(), 1);
    w.set_profiling(true);
    queue(&mut w, "inc");
    flush(&mut w);
    assert_eq!(w.profiled_submissions(), 2);
}

#[test]
fn scenario_trace_captures_unobserved_emissions_without_changing_delivery() {
    use ruvue_runtime::Behavior;
    let mut p = plan();
    p.events.get_mut("inc").unwrap().name = "burst".into();
    p.sites[1].model_events.insert("update-value".into(), 0);
    let port = TaskPort::default();
    let (mut view, _) =
        NativeView::mount_with_tasks(&p, &[create, create, create], false, port.clone()).unwrap();
    view.action("inc", &[]).unwrap();
    assert!(port.take_emission_trace().is_empty());
    port.enable_emission_trace(false);
    view.action("inc", &[]).unwrap();
    view.edit(2, &text("fresh")).unwrap();
    let rows = port.take_emission_trace();
    assert_eq!(
        rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(),
        ["tick", "tick", "update-value"]
    );
    assert_eq!(rows[2].args, [Scalar::String("fresh".into())]);
    assert!(rows.iter().all(|row| row.site == 1 && row.key.is_empty()));
    assert!(port.take_emission_trace().is_empty());
    for _ in 0..130 {
        view.action("inc", &[]).unwrap();
    }
    assert_eq!(port.take_emission_trace().len(), 257);
    view.action("inc", &[]).unwrap();
    assert_eq!(port.take_emission_trace().len(), 2);

    let port = TaskPort::default();
    port.enable_emission_trace(true);
    let (mut view, _) =
        NativeView::mount_with_tasks(&p, &[create, create, create], false, port.clone()).unwrap();
    view.edit(2, &text("private")).unwrap();
    let rows = port.take_emission_trace();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "update-value");
    assert_eq!(
        rows[0].args,
        [Scalar::Absent(ruvue_runtime::view::Type::String)]
    );
}

#[test]
fn stable_source_changes_patch_cells_and_preserve_epoch_through_structural_fallback() {
    use ruvue_runtime::{Behavior, native_view::lists};
    fn records(_: &[Scalar], _: &ruvue_runtime::app::Host) -> Result<Box<dyn Component>> {
        Ok(Box::new(State {
            items: (b'a'..=b'z').map(|b| char::from(b).to_string()).collect(),
            titles: true,
            ..Default::default()
        }))
    }
    let mut p = plan();
    let mut list = p.slots.remove(3);
    list.each.as_mut().unwrap().columns = vec![slot(0, Type::String, Expr::Local(1, Type::String))];
    p.slots = vec![list];
    p.events.get_mut("inc").unwrap().site = 0;
    p.events.retain(|_, e| e.list.is_none());
    let (mut view, initial) =
        NativeView::mount_host(&p, &[records, create, create], false).unwrap();
    let Value::String(raw) = &initial.entries[0].1 else {
        panic!()
    };
    let mut rows = serde_json::from_str(raw).unwrap();
    let mut revision = 0;
    for (event, index, title) in [
        ("inc", 0, "x"),
        ("inc", 0, "xx"),
        ("reverse", 25, "xx"),
        ("inc", 25, "xxx"),
    ] {
        view.action(event, &[]).unwrap();
        let patch = view.settle().unwrap();
        let Value::String(raw) = &patch.entries[0].1 else {
            panic!()
        };
        if raw.starts_with('{') {
            let changed = lists::apply(raw, &mut revision, &mut rows).unwrap();
            if event == "inc" {
                assert_eq!(changed, Some(vec![index]));
            }
        } else {
            assert_eq!(event, "reverse");
            rows = serde_json::from_str(raw).unwrap();
            revision = 0;
        }
        assert_eq!(rows[index]["v0"], title);
        assert_eq!(rows[index]["rvKey"], "1:a");
        assert_eq!(rows.len(), 26);
    }
    // No row-scoped handler can observe intermediate values on this view.
    view.begin_profile().unwrap();
    for _ in 0..2 {
        view.action("inc", &[]).unwrap();
        assert!(view.settle_intermediate().unwrap().entries.is_empty());
    }
    let patch = view.settle().unwrap();
    let Value::String(raw) = &patch.entries[0].1 else {
        panic!()
    };
    assert_eq!(
        lists::apply(raw, &mut revision, &mut rows).unwrap(),
        Some(vec![25])
    );
    assert_eq!(rows[25]["v0"], "xxxxx");
    assert_eq!(view.native_profile().rows, 1);

    view.action("remove", &[]).unwrap();
    view.settle_intermediate().unwrap();
    view.action("add", &[]).unwrap();
    let p = view.settle().unwrap();
    assert!(matches!(&p.entries[0].1,Value::String(raw) if raw.contains("rvEpoch")));
}

#[test]
fn mixed_list_corrects_mirror_when_the_action_keeps_the_authoritative_value() {
    fn records(_: &[Scalar], _: &ruvue_runtime::app::Host) -> Result<Box<dyn Component>> {
        Ok(Box::new(State {
            value: "A".into(),
            items: (b'a'..=b'z').map(|c| char::from(c).to_string()).collect(),
            titles: true,
            ..Default::default()
        }))
    }
    let mut p = plan();
    let mut list = p.slots.remove(3);
    list.each.as_mut().unwrap().columns = vec![slot(0, Type::String, Expr::Local(1, Type::String))];
    let mut input = slot(0, Type::String, Expr::Read(0));
    input.write = Some(Target::Field(0));
    p.slots = vec![input, slot(0, Type::String, Expr::Read(0)), list];
    p.events.retain(|name, _| name == "show");
    // A read-only draft must not invalidate the accepted list delta base.
    {
        use ruvue_runtime::{Behavior, native_view::lists};
        let (mut view, initial) =
            NativeView::mount_host(&p, &[records, create, create], false).unwrap();
        let Value::String(raw) = &initial.entries[2].1 else {
            panic!()
        };
        let mut rows = serde_json::from_str(raw).unwrap();
        let mut revision = 0;
        // A verified clean settlement must not traverse the same Vec again
        // at publication. Changed values must still reach the final patch.
        view.begin_profile().unwrap();
        view.action("show", &[]).unwrap();
        let scalar = view.settle_intermediate().unwrap();
        assert!(scalar.entries.iter().all(|(i, _)| *i != 2));
        assert!(view.settle().unwrap().entries.is_empty());
        assert_eq!(view.native_profile().reused_rows, 26);
        for draft in ["b", "c"] {
            view.edit(0, &text(draft)).unwrap();
            view.action("show", &[]).unwrap();
            assert!(
                view.settle_intermediate()
                    .unwrap()
                    .entries
                    .iter()
                    .all(|(i, _)| *i != 2)
            );
            let patch = view.settle().unwrap();
            let Value::String(delta) = &patch.entries.iter().find(|(i, _)| *i == 2).unwrap().1
            else {
                panic!()
            };
            assert_eq!(
                lists::apply(delta, &mut revision, &mut rows).unwrap(),
                Some(vec![0])
            );
            view.edit(1, &text("wrong")).unwrap();
            let corrected = view.settle().unwrap();
            assert!(corrected.entries.iter().all(|(i, _)| *i != 2));
        }
    }
    let plan = Box::leak(Box::new(p));
    let mut w = Worker::mount(
        move |_| NativeView::mount_host(plan, &[records, create, create], false),
        &[Kind::String, Kind::String, Kind::String],
        vec![text(""), text(""), text("")],
        || {},
    )
    .unwrap();
    w.checkpoint(WAIT).unwrap();
    for (i, draft) in [(0, "a"), (1, "wrong")] {
        w.edit(i, text(draft)).unwrap();
        queue(&mut w, "show");
        assert_eq!(entry(&flush(&mut w), i), &text("A"));
    }
}

#[test]
fn repeated_root_reads_publish_only_changed_slots_in_order() {
    use ruvue_runtime::Behavior;
    let mut p = plan();
    p.sites.truncate(1);
    p.events.retain(|k, _| k == "inc" || k == "hide");
    p.events.get_mut("inc").unwrap().site = 0;
    let label = slot(0, Type::String, Expr::Text(vec![Expr::Read(0)]));
    let flag = slot(0, Type::Bool, Expr::Read(1));
    p.slots = vec![label.clone(), flag.clone(), label, flag];
    let (mut view, initial) = NativeView::mount_host(&p, &[create], false).unwrap();
    assert_eq!(initial.entries.len(), 4);
    assert!(view.settle().unwrap().entries.is_empty());
    view.action("inc", &[]).unwrap();
    assert_eq!(
        view.settle_intermediate().unwrap().entries,
        [
            (0, Value::String("x".into())),
            (2, Value::String("x".into()))
        ]
    );
    view.action("hide", &[]).unwrap();
    assert_eq!(
        view.settle().unwrap().entries,
        [(1, Value::Bool(false)), (3, Value::Bool(false))]
    );
    view.action("inc", &[]).unwrap();
    assert_eq!(
        view.settle().unwrap().entries,
        [
            (0, Value::String("xx".into())),
            (2, Value::String("xx".into()))
        ]
    );
    let (mut full, _) = NativeView::mount_host(&p, &[create], true).unwrap();
    assert_eq!(full.settle().unwrap().entries.len(), 4);
}

#[test]
fn native_text_delta_keeps_order_and_falls_back_on_dense_and_guarded_views() {
    use ruvue_runtime::Behavior;
    let mut p = plan();
    p.sites.truncate(1);
    p.events.retain(|k, _| k == "inc" || k == "hide");
    p.events.get_mut("inc").unwrap().site = 0;
    let live = slot(0, Type::String, Expr::Text(vec![Expr::Read(0)]));
    let fixed = slot(0, Type::String, Expr::Const(Scalar::String("fixed".into())));
    p.slots = vec![fixed.clone(); 128];
    p.slots[3] = live.clone();
    p.slots[127] = live.clone();
    let copy = p.clone();
    let mut worker = Worker::mount(
        move |_| NativeView::mount_host(&copy, &[create], false),
        &[Kind::String; 128],
        vec![text(""); 128],
        || {},
    )
    .unwrap();
    worker.checkpoint(WAIT).unwrap();
    worker.edit(0, text("wrong")).unwrap();
    queue(&mut worker, "__rvEdited");
    assert_eq!(entry(&flush(&mut worker), 0), &text("fixed"));

    let (mut view, initial) = NativeView::mount_host(&p, &[create], false).unwrap();
    assert_eq!(initial.entries.len(), 128);
    assert!(view.settle().unwrap().entries.is_empty());
    view.action("inc", &[]).unwrap();
    assert_eq!(
        view.settle_intermediate().unwrap().entries,
        [
            (3, Value::String("x".into())),
            (127, Value::String("x".into()))
        ]
    );
    assert!(view.settle().unwrap().entries.is_empty());
    let mut small = p.clone();
    small.slots.truncate(4);
    assert_eq!(view.reproject(&small).unwrap().entries.len(), 4);
    view.finish_reproject(false).unwrap();
    view.action("inc", &[]).unwrap();
    assert_eq!(
        view.settle().unwrap().entries,
        [
            (3, Value::String("xx".into())),
            (127, Value::String("xx".into()))
        ]
    );
    assert_eq!(view.reproject(&small).unwrap().entries.len(), 4);
    view.finish_reproject(true).unwrap();
    assert_eq!(view.settle().unwrap().entries.len(), 4);
    // Full mode, guard and dense plans must retain the complete output.
    let (mut full, _) = NativeView::mount_host(&p, &[create], true).unwrap();
    assert_eq!(full.settle().unwrap().entries.len(), 128);
    p.slots[0] = slot(0, Type::Bool, Expr::Read(1));
    p.slots[3].guard = Some(0);
    let (mut guarded, _) = NativeView::mount_host(&p, &[create], false).unwrap();
    guarded.action("hide", &[]).unwrap();
    assert_eq!(guarded.settle().unwrap().entries.len(), 128);
    p.slots.fill(live);
    p.slots[64..].fill(fixed);
    let (mut dense, _) = NativeView::mount_host(&p, &[create], false).unwrap();
    dense.action("inc", &[]).unwrap();
    assert_eq!(dense.settle().unwrap().entries.len(), 128);
}

#[derive(Default)]
struct Signals {
    select: ruvue_runtime::app::Signal<bool>,
    left: ruvue_runtime::app::Signal<String>,
    right: ruvue_runtime::app::Signal<String>,
    other: ruvue_runtime::app::Signal<String>,
}
#[test]
fn cross_window_signals_follow_getter_dependencies_and_retire() {
    use ruvue_runtime::Behavior;
    use ruvue_runtime::app::{Host, WindowLease, batch};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    fn make(_: &[Scalar], host: &Host) -> Result<Box<dyn Component>> {
        Ok(Box::new(State {
            signals: Some(
                host.browser_window()
                    .unwrap()
                    .app()
                    .unwrap()
                    .shared()
                    .unwrap(),
            ),
            ..Default::default()
        }))
    }
    fn mount(signals: Arc<Signals>) -> (NativeView, TaskPort, WindowLease, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let port = TaskPort::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        let lease = WindowLease::root(Some(Default::default()));
        lease.bind(port.host());
        port.host()
            .browser_window()
            .unwrap()
            .app()
            .unwrap()
            .provide(signals)
            .unwrap();
        let mut p = plan();
        p.sites.truncate(1);
        p.events.clear();
        p.slots = (0..8)
            .map(|i| slot(0, Type::String, Expr::Read(i)))
            .collect();
        let (view, _) = NativeView::mount_with_tasks(&p, &[make], false, port.clone()).unwrap();
        (view, port, lease, wakes)
    }
    fn take(view: &mut NativeView, port: &TaskPort, expected: &str) {
        let id = port.next(None).unwrap().unwrap();
        view.begin_profile().unwrap();
        view.action("__rvTaskReady", &[Value::Number(id as f64)])
            .unwrap();
        let patch = view.settle().unwrap();
        assert_eq!(patch.entries, [(0, text(expected))]);
        assert_eq!(view.native_profile().reads, 1);
        assert_eq!(port.next(None).unwrap(), None);
    }
    let s = Arc::new(Signals::default());
    let churn = Arc::new(Signals::default());
    for i in 0..1000 {
        let (view, port, lease, wakes) = mount(churn.clone());
        churn.left.set(i.to_string());
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        drop(view);
        drop(lease);
        churn.left.set("retired".into());
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(port.next(None).unwrap().is_none());
    }
    assert_eq!(Arc::strong_count(&churn), 1);
    let (mut a, pa, _la, wa) = mount(s.clone());
    let (mut b, pb, _lb, wb) = mount(s.clone());
    let (independent, pc, _lc, _) = mount(Default::default());
    assert!(!s.left.set(String::new()));
    s.right.set("inactive".into());
    assert_eq!(pa.next(None).unwrap(), None);
    batch(|| {
        s.left.set("one".into());
        batch(|| s.left.update(|s| s.push_str(" two")));
        assert_eq!(wa.load(Ordering::SeqCst), 0);
    });
    assert_eq!(wa.load(Ordering::SeqCst), 1);
    assert_eq!(wb.load(Ordering::SeqCst), 1);
    take(&mut a, &pa, "one two");
    take(&mut b, &pb, "one two");
    s.select.set(true);
    take(&mut a, &pa, "inactive");
    take(&mut b, &pb, "inactive");
    s.left.set("stale".into());
    assert!(pa.next(None).unwrap().is_none());
    drop(a);
    std::thread::spawn(move || {
        for n in 0..10_000 {
            s.right.set(n.to_string());
        }
    })
    .join()
    .unwrap();
    take(&mut b, &pb, "9999");
    assert!(pa.next(None).unwrap().is_none());
    assert!(pc.next(None).unwrap().is_none());
    drop(independent);
    let signals = Arc::new(Signals::default());
    let port = TaskPort::default();
    let lease = WindowLease::root(Some(Default::default()));
    lease.bind(port.host());
    port.host()
        .browser_window()
        .unwrap()
        .app()
        .unwrap()
        .provide(signals.clone())
        .unwrap();
    let mut p = plan();
    p.sites.truncate(1);
    p.events.clear();
    p.slots = vec![
        slot(0, Type::String, Expr::Read(0)),
        slot(0, Type::String, Expr::Read(0)),
    ];
    let owner = port.clone();
    let mut worker = Worker::mount(
        move |_| NativeView::mount_with_tasks(&p, &[make], false, owner),
        &[Kind::String, Kind::String],
        vec![text(""), text("")],
        || {},
    )
    .unwrap();
    worker.checkpoint(WAIT).unwrap();
    let mut candidate = plan();
    candidate.sites.truncate(1);
    candidate.events.clear();
    candidate.slots = vec![slot(
        0,
        Type::String,
        Expr::Const(Scalar::String("candidate".into())),
    )];
    worker
        .try_reproject(&candidate, &[Kind::String], |_| {
            signals.left.set("during rollback".into());
            Err(Error::Busy)
        })
        .unwrap_err();
    let id = port.next(None).unwrap().unwrap();
    worker
        .push(
            "__rvTaskReady",
            vec![Value::Number(id as f64)],
            Policy::Ordered,
        )
        .unwrap();
    let output = flush(&mut worker);
    assert_eq!(entry(&output, 0), &text("during rollback"));
    assert_eq!(entry(&output, 1), &text("during rollback"));
}
