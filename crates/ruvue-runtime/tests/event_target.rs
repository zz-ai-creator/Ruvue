use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};
fn click() -> Event {
    Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap()
}
#[test]
fn identity_capture_and_options() {
    let router = Router::default();
    let el = router.mount(None).unwrap();
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    let listener = EventListener::new(move |_, ctx| {
        calls.set(calls.get() + 1);
        ctx.prevent_default()
    });
    let token = router
        .add_event_listener(
            el,
            Kind::Click,
            &listener,
            Options {
                passive: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        token,
        router
            .add_event_listener(
                el,
                Kind::Click,
                &listener.clone(),
                Options {
                    once: true,
                    ..Default::default()
                }
            )
            .unwrap()
    );
    router
        .add_event_listener(
            el,
            Kind::Click,
            &listener,
            Options {
                capture: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!router.dispatch_event(el, &click()).unwrap());
    assert_eq!(count.get(), 2);
    assert!(router.remove_event_listener(el, Kind::Click, &listener, true));
    assert!(!router.remove_event_listener(el, Kind::Click, &listener, true));
    assert!(router.dispatch_event(el, &click()).unwrap());
    assert_eq!(count.get(), 3);
    router.unmount(el);
    assert!(!router.remove_event_listener(el, Kind::Click, &listener, false));
    assert_eq!(
        router.add_event_listener(el, Kind::Click, &listener, Options::default()),
        Err(Error::Unmounted)
    );
}
#[test]
fn standalone_target_takes_a_snapshot_per_phase_and_resets_immediate_stop() {
    let router = Router::default();
    let target = router.mount(None).unwrap();
    let log = Rc::new(std::cell::RefCell::new(String::new()));
    let record = |ch| {
        let log = log.clone();
        EventListener::new(move |_, _| log.borrow_mut().push(ch))
    };
    let listen = |at, listener: &EventListener, options| {
        router
            .add_event_listener(at, Kind::Click, listener, options)
            .unwrap();
    };
    listen(target, &record('B'), Options::default());
    let late = record('L');
    let trace = log.clone();
    let capture = EventListener::new(move |router, _| {
        trace.borrow_mut().push('A');
        router
            .add_event_listener(target, Kind::Click, &late, Options::default())
            .unwrap();
    });
    listen(
        target,
        &capture,
        Options {
            capture: true,
            once: true,
            ..Default::default()
        },
    );
    let event = click();
    router.dispatch_event(target, &event).unwrap();
    log.borrow_mut().push('/');
    router.dispatch_event(target, &event).unwrap();
    let other = router.mount(None).unwrap();
    let stop = EventListener::new(|_, ctx| ctx.stop_immediate_propagation());
    listen(
        other,
        &stop,
        Options {
            once: true,
            ..Default::default()
        },
    );
    listen(other, &record('S'), Options::default());
    let stopped = click();
    router.dispatch_event(other, &stopped).unwrap();
    assert_eq!(&*log.borrow(), "ABL/BL");
    router.dispatch_event(other, &stopped).unwrap();
    assert_eq!(&*log.borrow(), "ABL/BLS");
}

#[test]
fn removal_and_nested_dispatch() {
    let router = Router::default();
    let el = router.mount(None).unwrap();
    let late = EventListener::new(|_, _| panic!("removed listener ran"));
    let other = late.clone();
    let early = EventListener::new(move |r, _| {
        assert!(r.remove_event_listener(el, Kind::Click, &other, false));
        assert!(r.dispatch_event(el, &click()).unwrap());
    });
    router
        .add_event_listener(
            el,
            Kind::Click,
            &early,
            Options {
                once: true,
                ..Default::default()
            },
        )
        .unwrap();
    router
        .add_event_listener(el, Kind::Click, &late, Options::default())
        .unwrap();
    router.dispatch_event(el, &click()).unwrap();
}

#[test]
fn signal_removes_pending_listeners_and_preserves_first_registration() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let el = router.mount(Some(root)).unwrap();
    let a = Rc::new(AbortController::new());
    let b = AbortController::new();
    let signal = a.signal();
    let abort = a.clone();
    router
        .listen(el, Kind::Click, Options::default(), move |_, _| {
            abort.abort()
        })
        .unwrap();
    let late = EventListener::new(|_, _| panic!("removed during dispatch"));
    let token = router
        .add_event_listener_with_signal(el, Kind::Click, &late, Options::default(), &signal)
        .unwrap();
    assert_eq!(
        router
            .add_event_listener_with_signal(el, Kind::Click, &late, Options::default(), &b.signal())
            .unwrap(),
        token
    );
    b.abort();
    assert_eq!(
        router
            .add_event_listener_with_signal(el, Kind::Click, &late, Options::default(), &signal)
            .unwrap(),
        token
    );
    router
        .add_event_listener_with_signal(root, Kind::Click, &late, Options::default(), &signal)
        .unwrap();
    router.dispatch_event(el, &click()).unwrap();
    assert!(signal.aborted());
    assert!(!router.remove(el, token.unwrap()));
    assert_eq!(
        router
            .add_event_listener_with_signal(el, Kind::Click, &late, Options::default(), &signal)
            .unwrap(),
        None
    );
    a.abort();
}

#[test]
fn abort_removes_all_listeners_before_callback_destructors_reenter() {
    struct Redispatch(Rc<Router>, Element);
    impl Drop for Redispatch {
        fn drop(&mut self) {
            self.0.dispatch(self.1, &click()).unwrap();
        }
    }

    let controller = AbortController::new();
    let router = Rc::new(Router::default());
    let el = router.mount(None).unwrap();
    let calls = Rc::new(Cell::new(0));
    for _ in 0..2 {
        let guard = Redispatch(router.clone(), el);
        let count = calls.clone();
        let listener = EventListener::new(move |_, _| {
            let _ = &guard;
            count.set(count.get() + 1);
        });
        router
            .add_event_listener_with_signal(
                el,
                Kind::Click,
                &listener,
                Options::default(),
                &controller.signal(),
            )
            .unwrap();
    }
    controller.abort();
    assert_eq!(calls.get(), 0);
    assert_eq!(Rc::strong_count(&router), 1);
}

#[test]
fn signal_does_not_retain_unmounted_callbacks() {
    let controller = AbortController::new();
    let router = Router::default();
    let el = router.mount(None).unwrap();
    let value = Rc::new(());
    let copy = value.clone();
    let listener = EventListener::new(move |_, _| {
        let _ = &copy;
    });
    router
        .add_event_listener_with_signal(
            el,
            Kind::Click,
            &listener,
            Options::default(),
            &controller.signal(),
        )
        .unwrap();
    drop(listener);
    router.unmount(el);
    assert_eq!(Rc::strong_count(&value), 1);
    controller.abort();
}

#[test]
fn custom_event_preserves_detail_and_case_without_native_defaults() {
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let child = router.mount(Some(parent)).unwrap();
    let seen = Rc::new(Cell::new(0));
    let count = seen.clone();
    let listener = EventListener::new(move |_, c| {
        assert_eq!(c.event.event_type(), "row:Pick");
        assert_eq!(c.event.detail::<u64>(), Some(&42));
        assert!(!c.event.is_trusted());
        count.set(count.get() + 1);
        c.prevent_default();
    });
    for node in [parent, child] {
        router
            .add_event_listener(node, "row:Pick", &listener, Options::default())
            .unwrap();
    }
    let event = Event::custom("row:Pick", 42_u64, EventInit::default());
    assert!(!event.composed());
    assert!(router.dispatch_event(child, &event).unwrap());
    assert_eq!(seen.get(), 1);
    let other = Event::custom("row:pick", (), EventInit::default());
    assert!(router.dispatch_event(child, &other).unwrap());
    assert_eq!(seen.get(), 1);
    let event = Event::custom(
        "row:Pick",
        42_u64,
        EventInit {
            bubbles: true,
            cancelable: true,
            composed: true,
        },
    );
    assert!(!router.dispatch_event(child, &event).unwrap());
    assert_eq!(seen.get(), 3);
    assert!(!router.remove_event_listener(child, "row:pick", &listener, false));
    assert!(router.remove_event_listener(child, "row:Pick", &listener, false));
}

#[test]
fn synchronous_listener_round_trip() {
    use ruvue_runtime::{Behavior, Patch, Value, Worker};
    use std::time::{Duration, Instant};
    struct Listener;
    impl Behavior for Listener {
        fn action(&mut self, _: &str, _: &[Value]) -> ruvue_runtime::Result<()> {
            let e = dom::PointerEvent::current()?;
            assert_eq!(e.event_type(), "click");
            e.prevent_default();
            Ok(())
        }
        fn settle(&mut self) -> ruvue_runtime::Result<Patch> {
            Ok(Patch::default())
        }
    }
    let mut worker =
        Worker::mount(|_| Ok((Listener, Patch::default())), &[], vec![], || {}).unwrap();
    worker.checkpoint(Duration::from_secs(5)).unwrap();
    for (depth, live) in [(1, false), (32, false), (1, true), (32, true)] {
        let tree = Router::default();
        let mut el = tree.mount(None).unwrap();
        for _ in 1..depth {
            el = tree.mount(Some(el)).unwrap();
        }
        if live {
            let port = worker.listener_port();
            tree.listen(el, Kind::Click, Options::default(), move |r, c| {
                port.invoke(r.listener_frame(c), "click", vec![])
                    .unwrap()
                    .apply(c)
            })
            .unwrap();
        }
        let mut times = Vec::new();
        for _ in 0..if cfg!(debug_assertions) { 1 } else { 101 } {
            let start = Instant::now();
            for _ in 0..100 {
                assert_eq!(tree.dispatch_event(el, &click()).unwrap(), !live);
            }
            times.push(start.elapsed().as_nanos() / 100);
        }
        times.sort_unstable();
        println!(
            "depth={depth} listener={live} batch=100 median_ns={} p95_ns={}",
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
    }
    worker.shutdown(Duration::from_secs(5)).unwrap();
}

#[test]
#[ignore = "release-only measurement, no machine-dependent threshold"]
fn measure_listener_document() {
    use ruvue_runtime::app::{ListenerDocument, WebOp, WebValue};
    use std::{hint::black_box, time::Instant};

    fn measure(n: usize, operation: &str, batch: u128, mut f: impl FnMut()) {
        let mut samples = Vec::new();
        for _ in 0..101 {
            let start = Instant::now();
            for _ in 0..batch {
                f();
            }
            samples.push(start.elapsed().as_nanos() / batch);
        }
        samples.sort_unstable();
        println!(
            "nodes={n} {operation} ns/op P50={} P95={} batch={batch}",
            samples[50], samples[95]
        );
    }
    for n in [32, 1024, 10000] {
        let names: Vec<_> = (0..n).map(|i| format!("id-{i}")).collect();
        let mut doc = ListenerDocument::default();
        let mut update = |reverse: bool| {
            doc.begin();
            for k in 0..n {
                let i = if reverse { n - 1 - k } else { k };
                doc.push(
                    i as u64 + 1,
                    None,
                    "button",
                    Some(&names[i]),
                    None,
                    ["row"].into_iter(),
                );
            }
            doc.finish();
        };
        update(false);
        measure(n, "refresh", 1, || update(false));
        let mut reverse = false;
        measure(n, "reorder", 1, || {
            reverse = !reverse;
            update(reverse)
        });
        update(false);
        let last = &names[n - 1];
        assert!(
            matches!(doc.query(0,WebOp::ById(last.clone())),WebValue::Nodes(ids) if ids==[n as u64])
        );
        measure(n, "by_id", 1000, || {
            black_box(doc.query(0, WebOp::ById(last.clone())));
        });
        let selector = format!("button.row#{last}");
        assert!(
            matches!(doc.query(0,WebOp::First(selector.clone())),WebValue::Nodes(ids) if ids==[n as u64])
        );
        measure(n, "selector_last", 5, || {
            black_box(doc.query(0, WebOp::First(selector.clone())));
        });
    }
}

#[test]
fn once_removal_does_not_turn_a_shared_dispatch_into_a_terminal_notification() {
    let router = Router::default();
    let el = router.mount(None).unwrap();
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    for once in [true, false] {
        let seen = seen.clone();
        let listener = EventListener::new(move |r, ctx| {
            seen.borrow_mut()
                .push((r.only_listener(ctx), ctx.event.default_prevented()));
            if once {
                ctx.prevent_default();
            }
        });
        router
            .add_event_listener(
                el,
                Kind::Click,
                &listener,
                Options {
                    once,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    assert!(!router.dispatch_event(el, &click()).unwrap());
    assert!(router.dispatch_event(el, &click()).unwrap());
    assert_eq!(
        *seen.borrow(),
        [(false, false), (false, true), (true, false)]
    );
}
#[test]
fn event_keeps_target_but_clears_dispatch_state() {
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let child = router.mount(Some(parent)).unwrap();
    let event = click();
    assert_eq!(event.target(), None);
    assert_eq!(event.current_target(), None);
    assert_eq!(event.event_phase(), 0);
    let phases = Rc::new(std::cell::RefCell::new(Vec::new()));
    for (at, capture) in [
        (parent, true),
        (child, true),
        (child, false),
        (parent, false),
    ] {
        let phases = phases.clone();
        let handler = EventListener::new(move |router, c| {
            assert_eq!(c.event.target(), Some(child));
            assert_eq!(c.event.current_target(), Some(at));
            assert_eq!(c.event.event_phase(), c.phase.number());
            phases.borrow_mut().push(c.event.event_phase());
            assert_eq!(
                router.dispatch_event(parent, c.event),
                Err(Error::Reentrant)
            );
            let inner = Event::custom("inner", (), EventInit::default());
            assert!(router.dispatch_event(parent, &inner).unwrap());
            assert_eq!(inner.target(), Some(parent));
            assert_eq!(c.event.target(), Some(child));
            assert_eq!(c.event.current_target(), Some(at));
        });
        router
            .add_event_listener(
                at,
                "click",
                &handler,
                Options {
                    capture,
                    once: true,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    event.stop_propagation();
    assert!(router.dispatch_event(child, &event).unwrap());
    assert!(phases.borrow().is_empty());
    assert!(router.dispatch_event(child, &event).unwrap());
    assert_eq!(*phases.borrow(), [1, 2, 2, 3]);
    assert_eq!(event.target(), Some(child));
    assert_eq!(event.current_target(), None);
    assert_eq!(event.event_phase(), 0);
    event.prevent_default();
    assert!(!router.dispatch_event(parent, &event).unwrap());
    assert_eq!(event.target(), Some(parent));
}

#[test]
fn event_flags_survive_only_for_their_dom_lifetime() {
    let router = Router::default();
    let at = router.mount(None).unwrap();
    let event = click();
    let passive = EventListener::new(|_, c| {
        c.event.prevent_default();
        assert!(!c.event.default_prevented());
        c.event.stop_immediate_propagation();
    });
    router
        .add_event_listener(
            at,
            "click",
            &passive,
            Options {
                passive: true,
                once: true,
                ..Default::default()
            },
        )
        .unwrap();
    let cancel = EventListener::new(|_, c| c.event.prevent_default());
    router
        .add_event_listener(at, "click", &cancel, Options::default())
        .unwrap();
    assert!(router.dispatch_event(at, &event).unwrap());
    assert!(!router.dispatch_event(at, &event).unwrap());
    let noncancelable = Event::custom("x", (), EventInit::default());
    noncancelable.prevent_default();
    assert!(!noncancelable.default_prevented());
}

#[test]
fn unwinding_releases_current_target_and_passive_state() {
    let router = Router::default();
    let node = router.mount(None).unwrap();
    let event = click();
    let listener = EventListener::new(|_, c| {
        c.event.stop_immediate_propagation();
        c.event.prevent_default();
        panic!("interrupt the listener");
    });
    router
        .add_event_listener(
            node,
            "click",
            &listener,
            Options {
                passive: true,
                once: true,
                ..Default::default()
            },
        )
        .unwrap();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    router
        .add_event_listener(
            node,
            "click",
            &EventListener::new(move |_, _| seen.set(seen.get() + 1)),
            Options::default(),
        )
        .unwrap();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        router.dispatch_event(node, &event)
    }));
    assert!(failed.is_err());
    assert_eq!(event.target(), Some(node));
    assert_eq!(event.current_target(), None);
    assert_eq!(event.event_phase(), 0);
    assert!(!event.default_prevented());
    event.prevent_default();
    assert!(!router.dispatch_event(node, &event).unwrap());
    assert_eq!(calls.get(), 1);
}

#[test]
fn reentrant_dispatch_precedes_target_lookup_after_removal() {
    let router = Router::default();
    let node = router.mount(None).unwrap();
    let listener = EventListener::new(move |tree, ctx| {
        tree.unmount(node);
        assert_eq!(tree.dispatch_event(node, ctx.event), Err(Error::Reentrant));
        assert_eq!(ctx.event.current_target(), Some(node));
        assert_eq!(ctx.event.event_phase(), 2);
        ctx.event.prevent_default();
    });
    router
        .add_event_listener(node, "click", &listener, Options::default())
        .unwrap();
    let event = click();
    assert!(!router.dispatch_event(node, &event).unwrap());
    assert_eq!(event.current_target(), None);
    assert_eq!(event.target(), Some(node));
    assert_eq!(router.dispatch_event(node, &event), Err(Error::Unmounted));
    let replacement = router.mount(None).unwrap();
    assert!(!router.dispatch_event(replacement, &event).unwrap());
    assert_eq!(event.target(), Some(replacement));
}

#[test]
fn standalone_target_stop_finishes_capture_and_resets_before_redispatch() {
    let router = Router::default();
    let target = router.mount(None).unwrap();
    let log = Rc::new(std::cell::RefCell::new(String::new()));
    for (label, capture, once) in [('A', true, true), ('B', true, false), ('C', false, false)] {
        let seen = log.clone();
        let listener = EventListener::new(move |_, ctx| {
            seen.borrow_mut().push(label);
            if label == 'A' {
                ctx.stop_propagation();
            }
        });
        router
            .add_event_listener(
                target,
                Kind::Click,
                &listener,
                Options {
                    capture,
                    once,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let event = click();
    assert!(router.dispatch_event(target, &event).unwrap());
    assert_eq!(&*log.borrow(), "AB");
    log.borrow_mut().push('/');
    assert!(router.dispatch_event(target, &event).unwrap());
    assert_eq!(&*log.borrow(), "AB/BC");
}

#[test]
fn abort_preserves_first_dom_exception() {
    let controller = AbortController::new();
    let signal = controller.signal();
    assert!(signal.reason().is_none());
    assert_eq!(signal.throw_if_aborted(), Ok(()));
    controller.abort();
    let first = signal.reason().unwrap();
    assert_eq!((first.name(), first.code()), ("AbortError", 20));
    controller.abort_with_reason(DomException::new("late", "TimeoutError"));
    assert!(std::ptr::eq(first, signal.throw_if_aborted().unwrap_err()));
    let other = AbortController::new();
    other.abort_with_reason(DomException::new("expired", "TimeoutError"));
    other.abort();
    let signal = other.signal();
    let reason = signal.reason().unwrap();
    assert_eq!(reason.code(), 23);
    assert_eq!(reason.to_string(), "TimeoutError: expired");
    assert_eq!(DomException::default().name(), "Error");
    assert_eq!(DomException::new("", "Custom").code(), 0);
}

#[test]
fn ordered_listeners_follow_the_mounted_target_through_reordering() {
    use std::cell::RefCell;
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let target = router.mount(Some(parent)).unwrap();
    let trace = Rc::new(RefCell::new(String::new()));
    let log = trace.clone();
    let template = EventListener::new(move |_, ctx| {
        assert_eq!(ctx.target(), target);
        log.borrow_mut().push('T');
        ctx.prevent_default();
    });
    let log = trace.clone();
    let program = EventListener::new(move |_, _| log.borrow_mut().push('P'));
    let add = |listener: &EventListener| {
        router
            .add_event_listener(target, "notify", listener, Options::default())
            .unwrap()
    };
    let fire = || {
        let event = Event::custom(
            "notify",
            (),
            EventInit {
                cancelable: true,
                ..Default::default()
            },
        );
        let accepted = router.dispatch_event(target, &event).unwrap();
        trace.borrow_mut().push(if accepted { '+' } else { '-' });
        trace.take()
    };
    add(&template);
    let token = add(&program);
    assert_eq!(fire(), "TP-");
    let sibling = router.mount(Some(parent)).unwrap();
    router.reparent(target, Some(sibling)).unwrap();
    assert_eq!(add(&program), token);
    assert_eq!(fire(), "TP-");
    assert!(router.remove_event_listener(target, "notify", &template, false));
    assert_eq!(fire(), "P+");
    add(&template);
    assert_eq!(fire(), "PT-");
    router.reparent(target, Some(parent)).unwrap();
    assert!(router.unmount(sibling));
    assert_eq!(fire(), "PT-");
    assert!(router.remove_event_listener(target, "notify", &program, false));
    assert_eq!(fire(), "T-");
}

#[test]
fn global_listener_phases_keep_one_event_and_abort_across_targets() {
    use std::cell::RefCell;
    let router = Router::default();
    let window = router.environment_target(true);
    let document = router.environment_target(false);
    let leaf = router.mount(None).unwrap();
    let owner = AbortController::new();
    let log = Rc::new(RefCell::new(String::new()));
    let event = Rc::new(click());
    for (target, capture, phase, mark) in [
        (window, true, 1, 'W'),
        (document, true, 1, 'D'),
        (leaf, true, 2, 'T'),
        (leaf, false, 2, 't'),
        (document, false, 3, 'd'),
        (window, false, 3, 'w'),
    ] {
        let trace = log.clone();
        let expected = event.clone();
        let listener = EventListener::new(move |_, ctx| {
            assert!(std::ptr::eq(ctx.event, expected.as_ref()));
            assert_eq!(ctx.event.current_target(), Some(target));
            assert_eq!(ctx.target(), leaf);
            assert_eq!(ctx.event.event_phase(), phase);
            // The low-level router keeps environment targets separate from the element path.
            assert_eq!(ctx.composed_path(), [leaf]);
            if mark == 'T' {
                ctx.prevent_default();
            }
            assert_eq!(
                ctx.event.default_prevented(),
                matches!(mark, 'T' | 't' | 'd' | 'w')
            );
            trace.borrow_mut().push(mark);
        });
        router
            .add_event_listener_with_signal(
                target,
                Kind::Click,
                &listener,
                Options {
                    capture,
                    ..Default::default()
                },
                &owner.signal(),
            )
            .unwrap()
            .unwrap();
    }
    assert!(!router.dispatch_event(leaf, &event).unwrap());
    assert_eq!(log.take(), "WDTtdw");
    assert_eq!(event.current_target(), None);
    assert_eq!(event.event_phase(), 0);
    owner.abort();
    assert!(router.dispatch_event(leaf, &click()).unwrap());
    assert!(log.borrow().is_empty());
}
