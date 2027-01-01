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
fn timeout_actions_follow_the_delivering_task_not_the_key() {
    let port = TaskPort::default();
    let mut a = scope::<()>(&port).with_actions(&["tick"]);
    let mut b = Tasks::<()>::attach(&port, &("other".into(), "2:y".into())).with_actions(&["tick"]);
    let mut routes = Routes::default();
    a.set_timeout_action("first", 0, "tick").unwrap();
    for (index, expected) in [1, 1, 1, 1, 1, 1, 4, 4, 4].into_iter().enumerate() {
        port.update_routes(&mut routes);
        assert_eq!(routes.deadlines.len(), 1);
        let (&id, &deadline) = routes.deadlines.first_key_value().unwrap();
        assert_eq!(deadline, (expected, false));
        let (sender, receiver) = if index % 2 == 0 {
            (&mut a, &mut b)
        } else {
            (&mut b, &mut a)
        };
        let (_, level) = port.owner(id, true).unwrap();
        let _scope = port.enter_timer(level);
        assert_eq!(sender.take_action(id), Some("tick"));
        assert_eq!(sender.take_action(id), None);
        receiver.set_timeout_action("next", 1, "tick").unwrap();
        assert_eq!(
            receiver.set_timeout_action("next", 0, "missing"),
            Err(TaskError::Unavailable)
        );
        assert_eq!(
            receiver.set_timeout_action("next", u64::MAX, "tick"),
            Err(TaskError::InvalidDelay)
        );
    }
    // Unrelated actions and new input run outside the previous timer.
    b.cancel("next");
    b.set_timeout_action("next", 2, "tick").unwrap();
    a.after_action("other", 1, "tick").unwrap();
    port.update_routes(&mut routes);
    assert_eq!(
        routes.deadlines.values().copied().collect::<Vec<_>>(),
        [(2, false), (1, false)]
    );
    assert_eq!(
        a.after_action("other", 0, "tick"),
        Err(TaskError::InvalidDelay)
    );
}

#[test]
fn web_timeout_floor_does_not_affect_regular_action_deadlines() {
    let port = TaskPort::default();
    let mut tasks = scope::<()>(&port).with_actions(&["callback"]);
    let _scope = port.enter_timer(6);
    tasks.after_action("plain", 1, "callback").unwrap();
    tasks.set_timeout_action("short", 0, "callback").unwrap();
    tasks.set_timeout_action("long", 12, "callback").unwrap();
    let mut routes = Routes::default();
    port.update_routes(&mut routes);
    assert_eq!(
        routes.deadlines.values().copied().collect::<Vec<_>>(),
        [(1, false), (4, false), (12, false)]
    );
    drop(tasks);
    port.update_routes(&mut routes);
    assert!(routes.deadlines.is_empty());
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
        let mut timers = Routes::default();
        port.update_routes(&mut timers);
        let old = *timers.deadlines.keys().next().unwrap();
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
        port.update_routes(&mut timers);
        assert!(timers.deadlines.is_empty());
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
    t.after("work", 10, |v| *v = 1).unwrap();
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
    t.after("work", 10, |v| *v = 0).unwrap();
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
        port.host().present(crate::app::Viewport {
            mounted: count,
            ..Default::default()
        });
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
fn web_ready_has_no_deadline_and_coalesces_window_changes() {
    let port = TaskPort::default();
    let mut tasks = scope::<usize>(&port);
    tasks.on_web_ready("web", &[], |count| *count += 1).unwrap();
    let mut routes = Routes::default();
    port.update_routes(&mut routes);
    let (&id, route) = routes.web.first_key_value().unwrap();
    assert_eq!(*route, u8::MAX);
    assert!(routes.deadlines.is_empty());
    let host = tasks.host();
    let mut view = crate::app::Viewport::default();
    host.present(view.clone());
    assert_ne!(host.take_web_ready(), 0);
    for _ in 0..1000 {
        host.present(view.clone());
        assert_eq!(host.take_web_ready(), 0);
    }
    view.logical = [100., 200.];
    host.present(view);
    host.mark_web_ready(crate::app::WebChanges::INPUT);
    assert_ne!(host.take_web_ready(), 0);
    assert_eq!(host.take_web_ready(), 0);
    let mut count = 0;
    assert!(tasks.deliver(&mut count, id, true));
    assert_eq!(count, 1);
    tasks.cancel("web");
    port.update_routes(&mut routes);
    assert!(routes.web.is_empty());
}

#[test]
fn frame_batch_backpressure_preserves_order_and_filters_cancelled() {
    let port = TaskPort::default();
    let mut scopes = Vec::new();
    for i in 0..MAX_SLOTS {
        let mut s = Tasks::<usize>::attach(&port, &("row".into(), i.to_string()));
        s.after_frame("next", |n| *n += 1).unwrap();
        scopes.push(s);
    }
    let batch = port.frame_batch();
    assert_eq!(batch.len(), MAX_SLOTS);
    let expected = batch[1..].to_vec();
    scopes[0].cancel("next");
    scopes[0].after_frame("next", |n| *n += 1).unwrap();
    port.retry_frames(batch);
    let retry = port.frame_batch();
    assert_eq!(&retry[..MAX_SLOTS - 1], expected);
    let mut count = 0;
    for (s, id) in scopes[1..].iter_mut().zip(&retry) {
        assert!(s.deliver(&mut count, *id, true));
    }
    assert!(scopes[0].deliver(&mut count, *retry.last().unwrap(), true));
    assert_eq!(count, MAX_SLOTS);
}
#[test]
fn desktop_filters_before_waking() {
    let mut routes = Routes::default();
    routes.web.insert(1, crate::app::WebChanges::PERFORMANCE);
    assert!(!routes.interested(crate::app::WebChanges::VIEWPORT));
    routes.script = crate::app::WebChanges::INPUT;
    assert!(routes.interested(crate::app::WebChanges::INPUT));
    assert!(routes.interested(crate::app::WebChanges::PERFORMANCE));
}

#[test]
fn listener_poll_restores_non_default_state_even_when_dispatch_is_closed() {
    use super::listener::{Slot, run};

    struct Local(Rc<Cell<usize>>);
    let port = TaskPort::default();
    let local = Rc::new(Cell::new(0));
    let mut slot = Slot::new(Local(local.clone()));
    let original = scope::<Local>(&port);
    let owner = original.owner.clone();
    let mut tasks = Some(original);
    let result = run(&mut slot, &mut tasks, |mut frame| async move {
        let (state, tasks) = frame.parts();
        state.0.set(1);
        let node = tasks.host().node(1);
        frame.click(node).await;
        panic!("a failed dispatch must never resume the tail");
    });
    assert!(matches!(result, Err(crate::Error::Closed)));
    assert_eq!(local.get(), 1);
    assert_eq!(Rc::strong_count(&local), 2);
    assert!(tasks.as_ref().unwrap().owns_listener(&owner));
    let other = scope::<Local>(&port);
    assert!(!other.owns_listener(&owner));

    let events = run(&mut slot, &mut tasks, |mut frame| async move {
        let (state, _) = frame.parts();
        state.0.set(state.0.get() + 1);
        Ok(vec![("done".into(), vec![])])
    })
    .unwrap();
    assert_eq!(events[0].0, "done");
    assert_eq!(local.get(), 2);
    assert_eq!(Rc::strong_count(&local), 2);
    assert!(tasks.unwrap().owns_listener(&owner));
}

#[test]
fn font_tasks_transfer_borrowed_bytes_and_cancel_replaced_loads() {
    use crate::resources::FontAsset;
    use std::borrow::Cow;
    static DATA: &[u8] = &[1, 2, 3];
    let port = TaskPort::default();
    let mut tasks = scope::<Vec<crate::web::FontFace>>(&port);
    let mut state = Vec::new();
    let (entered, ready) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    tasks
        .load_font(
            "font",
            "OldFace".into(),
            "asset:///old.ttf".into(),
            move |_| {
                entered.send(()).unwrap();
                gate.recv_timeout(Duration::from_secs(3)).unwrap();
                None
            },
            |_, _| panic!("stale delivery"),
        )
        .unwrap();
    ready.recv_timeout(Duration::from_secs(3)).unwrap();
    let owner = std::thread::current().id();
    tasks
        .load_font(
            "font",
            "NewFace".into(),
            "asset:///new.ttf".into(),
            move |key| {
                assert_ne!(std::thread::current().id(), owner);
                assert_eq!(key, "@assets/new.ttf");
                Some(FontAsset::Bytes(Cow::Borrowed(DATA)))
            },
            |s, result| s.push(result.unwrap()),
        )
        .unwrap();
    release.send(()).unwrap();
    tasks.deliver(&mut state, wait(&port), false);
    assert_eq!(state.len(), 1);
    assert_eq!(state[0].source().as_ref().as_ptr(), DATA.as_ptr());
}
