use super::*;
use std::{cell::Cell, rc::Rc, time::Duration};

fn wait(port: &TaskPort) -> usize {
    port.next(Some(Instant::now() + Duration::from_secs(3)))
        .unwrap()
        .unwrap()
}
fn scope<S>(port: &TaskPort) -> Tasks<S> {
    Tasks::attach(port, &("view".into(), "1:x".into()))
}

#[test]
fn ordered_jobs_complete_backwards_but_apply_on_the_owner_in_order() {
    let port = TaskPort::default();
    let mut tasks = scope::<Vec<i32>>(&port);
    let mut state = vec![];
    let (send, recv) = mpsc::channel();
    let callbacks = Rc::new(Cell::new(0));
    let local = callbacks.clone();
    tasks
        .ordered(
            "one",
            None,
            move |_| recv.recv().unwrap(),
            move |s, v| {
                local.set(local.get() + 1);
                s.push(v.unwrap());
            },
        )
        .unwrap();
    tasks
        .ordered("one", Some(10), |_| 2, |s, v| s.push(v.unwrap()))
        .unwrap();
    let second = wait(&port);
    assert!(!tasks.deliver(&mut state, second, false));
    assert!(state.is_empty());
    assert!(port.owner(second, true).is_none());
    tasks
        .latest("other", None, |_| 3, |s, v| s.push(v.unwrap()))
        .unwrap();
    assert!(tasks.deliver(&mut state, wait(&port), false));
    assert_eq!(state, [3]);
    send.send(1).unwrap();
    let first = wait(&port);
    assert!(tasks.deliver(&mut state, first, false));
    assert!(!tasks.deliver(&mut state, first, false));
    assert_eq!(state, [3, 1, 2]);
    assert_eq!(callbacks.get(), 1);
    assert!(port.0.registry.lock().unwrap().slots.is_empty());
}

#[test]
fn cancellation_timeout_and_replacement_reject_late_returns() {
    for action in ["cancel", "replace", "timeout", "unmount"] {
        let port = TaskPort::default();
        let mut tasks = scope::<Vec<Outcome<i32>>>(&port);
        let mut state = vec![];
        let (entered, started) = mpsc::channel();
        let (release, block) = mpsc::channel();
        let (exited, done) = mpsc::channel();
        tasks
            .latest(
                "read",
                Some(25),
                move |token| {
                    entered.send(()).unwrap();
                    block.recv().unwrap();
                    exited.send(token.is_cancelled()).unwrap();
                    1
                },
                |s, v| s.push(v),
            )
            .unwrap();
        started.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut timers = BTreeMap::new();
        port.update_clocks(&mut timers);
        let old = *timers.keys().next().unwrap();
        match action {
            "cancel" => tasks.cancel("read"),
            "replace" => {
                tasks.latest("read", None, |_| 2, |s, v| s.push(v)).unwrap();
                tasks.deliver(&mut state, wait(&port), false);
            }
            "timeout" => {
                assert!(tasks.deliver(&mut state, old, true));
            }
            _ => {
                drop(tasks);
                tasks = scope(&port);
            }
        }
        release.send(()).unwrap();
        assert!(done.recv_timeout(Duration::from_secs(3)).unwrap());
        assert!(!tasks.deliver(&mut state, old, false));
        assert!(!tasks.deliver(&mut state, old, true));
        assert!(port.owner(old, false).is_none());
        assert_eq!(port.next(None).unwrap(), None);
        port.update_clocks(&mut timers);
        assert!(timers.is_empty());
        assert_eq!(
            state,
            match action {
                "replace" => vec![Ok(2)],
                "timeout" => vec![Err(TaskError::Timeout)],
                _ => vec![],
            }
        );
    }
}

#[test]
fn scopes_isolate_windows_and_drop_callbacks_once() {
    struct CountDrop(Rc<Cell<usize>>);
    impl Drop for CountDrop {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let a = TaskPort::default();
    let b = TaskPort::default();
    let mut first = scope::<Rc<Cell<usize>>>(&a);
    let mut second = scope::<Rc<Cell<usize>>>(&b);
    let drops = Rc::new(Cell::new(0));
    let watch = CountDrop(drops.clone());
    first.after("tick", 1, move |_| drop(watch)).unwrap();
    second.every("tick", 1, |s| s.set(s.get() + 1)).unwrap();
    first.cancel("tick");
    first.cancel("tick");
    drop(first);
    assert_eq!(drops.get(), 1);
    assert!(a.owner(1, true).is_none());
    assert!(b.owner(1, true).is_some());
    let mut local = Rc::new(Cell::new(0));
    for _ in 0..3 {
        assert!(second.deliver(&mut local, 1, true));
    }
    assert_eq!(local.get(), 3);
    drop(second);
    assert!(b.owner(1, true).is_none());
}

#[test]
fn timers_are_bounded_and_do_not_accumulate_across_remounts() {
    let port = TaskPort::default();
    for _ in 0..10000 {
        let mut tasks = scope::<()>(&port);
        tasks.every("poll", 2, |_| {}).unwrap();
        tasks.after("once", 1, |_| {}).unwrap();
        assert_eq!(port.0.registry.lock().unwrap().slots.len(), 2);
    }
    let mut scopes = Vec::new();
    for _ in 0..MAX_SLOTS {
        let mut tasks = scope::<()>(&port);
        tasks.after("once", 1, |_| {}).unwrap();
        scopes.push(tasks);
    }
    let mut extra = scope::<()>(&port);
    assert_eq!(extra.after("poll", 2, |_| {}), Err(TaskError::Busy));
    drop(scopes);
    assert_eq!(extra.every("tick", 0, |_| {}), Err(TaskError::InvalidDelay));
    assert_eq!(
        extra.after("tick", u64::MAX, |_| {}),
        Err(TaskError::InvalidDelay)
    );
    assert!(port.0.registry.lock().unwrap().slots.is_empty());
}

#[test]
fn failure_is_local_and_cancelled_threads_still_count_until_exit() {
    let port = TaskPort::default();
    let mut tasks = scope::<Vec<Outcome<()>>>(&port);
    let mut state = vec![];
    tasks
        .ordered("fetch", None, |_| panic!("expected"), |s, v| s.push(v))
        .unwrap();
    tasks.deliver(&mut state, wait(&port), false);
    assert_eq!(state, [Err(TaskError::Panicked)]);
    let mut gates = vec![];
    for _ in 0..MAX_RUNNING {
        let (open, gate) = mpsc::channel::<()>();
        tasks
            .latest(
                "fetch",
                None,
                move |_| {
                    let _ = gate.recv();
                },
                |_, _| {},
            )
            .unwrap();
        gates.push(open);
    }
    assert_eq!(
        tasks.latest("fetch", None, |_| (), |_, _| {}),
        Err(TaskError::Busy)
    );
    tasks.cancel("fetch");
    drop(gates);
    assert!(port.0.registry.lock().unwrap().slots.is_empty());
}

#[test]
fn keyed_timing_helpers_replace_suppress_and_retire() {
    let port = TaskPort::default();
    let mut t = scope::<i32>(&port);
    t.once("work", 10, |v| *v = 1).unwrap();
    t.debounce("work", 20, |v| *v = 2).unwrap();
    let mut v = 0;
    assert!(!t.deliver(&mut v, 1, true));
    assert!(t.deliver(&mut v, 2, true));
    assert_eq!(v, 2);
    assert!(!t.pending("work"));
    assert!(t.throttle("work", 20, |v| *v += 1).unwrap());
    assert!(!t.throttle("work", 20, |v| *v += 10).unwrap());
    assert!(t.deliver(&mut v, 3, true));
    assert_eq!(v, 3);
    t.delay("work", 10, |v| *v = 0).unwrap();
    t.cancel("work");
    assert!(!t.deliver(&mut v, 4, true));
    assert_eq!(v, 3);
}

#[test]
fn host_watch_coalesces_and_cancels() {
    let port = TaskPort::default();
    let mut t = scope::<Vec<usize>>(&port);
    let mut state = vec![];
    t.watch_host(
        "viewport",
        20,
        |h| h.viewport().map(|v| v.mounted),
        |values, v| values.push(v.unwrap_or_default()),
    )
    .unwrap();
    for count in [1, 2, 3] {
        port.host().publish(
            crate::app::Viewport {
                mounted: count,
                ..Default::default()
            },
            BTreeMap::new(),
        );
    }
    assert!(t.deliver(&mut state, 1, true));
    t.deliver(&mut state, 1, true);
    assert_eq!(state, vec![3]);
    t.cancel("viewport");
    assert!(!t.deliver(&mut state, 1, true));
}

#[test]
fn frame_queue_coalesces_per_scope_and_rejects_late_delivery() {
    let port = TaskPort::default();
    let mut a = scope::<usize>(&port);
    let mut b = Tasks::<usize>::attach(&port, &("other".into(), "".into()));
    let mut state = 0;
    a.after_frame("paint", |_| panic!()).unwrap();
    a.after_frame("paint", |s| *s += 1).unwrap();
    b.after_frame("paint", |_| panic!()).unwrap();
    let batch = port.frame_batch();
    assert_eq!(batch.len(), 2);
    assert!(port.frame_batch().is_empty());
    assert!(port.next(None).unwrap().is_none());
    drop(b);
    assert!(port.frame_owner(batch[1]).is_none());
    assert!(a.deliver(&mut state, batch[0], true));
    assert!(!a.deliver(&mut state, batch[0], true));
    assert_eq!(state, 1);
    a.after_frame("paint", |_| panic!()).unwrap();
    a.cancel("paint");
    assert!(port.frame_batch().is_empty());
}

#[test]
fn notifier_coalesces_across_threads_and_invalidates_stale_handles() {
    let port = TaskPort::default();
    let mut tasks = scope::<usize>(&port);
    let old = tasks.on_notify("data", |_| panic!()).unwrap();
    assert!(old.notify());
    let signal = tasks.on_notify("data", |n| *n += 1).unwrap();
    assert!(!old.notify());
    let copy = signal.clone();
    std::thread::spawn(move || {
        for _ in 0..1000 {
            assert!(copy.notify());
        }
    })
    .join()
    .unwrap();
    let id = wait(&port);
    assert!(signal.notify());
    assert!(port.next(None).unwrap().is_none());
    assert!(port.frame_batch().is_empty());
    let mut state = 0;
    assert!(tasks.deliver(&mut state, id, false));
    assert!(!tasks.deliver(&mut state, id, false));
    assert_eq!(state, 1);
    assert!(signal.notify());
    drop(tasks);
    assert!(!signal.notify());
    assert!(port.next(None).unwrap().is_none());
    assert!(port.owner(id, false).is_none());
}

#[test]
fn resize_observation_is_ordered_scoped_and_does_not_drain_completions() {
    use crate::app::*;
    let port = TaskPort::default();
    let mut tasks = scope::<Vec<u64>>(&port);
    let host = port.host();
    assert!(matches!(
        tasks.resize_observer("size", |_, _, _| {}),
        Err(TaskError::Unavailable)
    ));
    host.enable_layout_boxes();
    let node = |instance| MountedElement {
        id: "row".into(),
        parents: vec![],
        node: Element {
            instance,
            ..Default::default()
        },
    };
    host.publish_frame(
        Viewport::default(),
        Default::default(),
        vec![node(1), node(2)],
    );
    let refs = host.elements("row", None);
    let ob = tasks
        .resize_observer("size", |s, entries, _| {
            s.extend(entries.iter().map(|e| e.target))
        })
        .unwrap();
    assert!(ob.observe(&refs[1], ResizeBox::ContentBox));
    assert!(ob.observe(&refs[0], ResizeBox::DevicePixelContentBox));
    let sizes = |w, d| {
        Some(LayoutBoxes {
            content_rect: [2., 1., w, 8.],
            device_content_size: [d, 10],
            ..Default::default()
        })
    };
    let signal = tasks.on_notify("other", |s| s.push(99)).unwrap();
    assert!(signal.notify());
    let mut state = Vec::new();
    let (ids, js) = host.sample_sizes(|_| sizes(10., 10));
    assert!(js.is_empty());
    assert_eq!(ids.len(), 1);
    assert!(host.sample_sizes(|_| sizes(12., 12)).0.is_empty());
    assert!(tasks.deliver(&mut state, ids[0], false));
    assert_eq!(state, [2, 1]);
    let job = wait(&port);
    assert!(tasks.deliver(&mut state, job, false));
    let (ids, _) = host.sample_sizes(|_| sizes(12., 24));
    assert!(tasks.deliver(&mut state, ids[0], false));
    assert_eq!(state, [2, 1, 99, 1]);
    ob.unobserve(&refs[1]);
    host.publish_frame(Viewport::default(), Default::default(), vec![node(3)]);
    assert!(!ob.observe(&refs[0], ResizeBox::BorderBox));
    let (ids, _) = host.sample_sizes(|old| {
        assert_eq!(old, 1);
        None
    });
    assert!(tasks.deliver(&mut state, ids[0], false));
    assert_eq!(state, [2, 1, 99, 1, 1]);
    assert!(!host.observing_size());
    let new = host.elements("row", None).remove(0);
    assert!(ob.observe(&new, ResizeBox::BorderBox));
    let (ids, _) = host.sample_sizes(|_| {
        Some(LayoutBoxes {
            border_size: [1., 1.],
            ..Default::default()
        })
    });
    tasks.cancel("size");
    assert!(!tasks.deliver(&mut state, ids[0], false));
    assert!(!ob.observe(&new, ResizeBox::BorderBox));
    assert!(!host.observing_size());
}
