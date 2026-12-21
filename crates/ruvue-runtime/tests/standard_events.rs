use ruvue_runtime::events::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
fn click() -> Event {
    Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap()
}
fn key(k: &str) -> Event {
    Event::new(
        Kind::Keyup,
        Data::Keyboard(Key {
            key: k.into(),
            code: String::new(),
            repeat: false,
            is_composing: false,
            modifiers: Modifiers::default(),
        }),
        true,
        true,
    )
    .unwrap()
}
#[test]
fn snapshots_validate_phase_and_anonymous_path_positions() {
    let path = r#"[1,["","","root"]]"#;
    let flags = [true, true, false, false, true];
    let make = |phase, time| EventSnapshot::from_projection("click", phase, time, flags, path);
    let e = make(3., 0.).unwrap();
    assert_eq!(e.kind, Kind::Click);
    assert_eq!(e.phase, Phase::Bubble);
    assert_eq!(e.current_target_id(), "");
    assert_eq!(e.composed_path().current_index(), 1);
    assert!(make(0., 0.).is_err());
    assert!(make(2., 0.).is_err());
    assert!(make(1., f64::NAN).is_err());
    assert!(EventSnapshot::from_projection("bad", 1., 1., flags, path).is_err());
}

#[test]
fn guarded_controls_read_current_flags_and_modifiers() {
    for (field, modifiers) in [
        (
            "s",
            Modifiers {
                shift_key: true,
                ..Default::default()
            },
        ),
        (
            "k",
            Modifiers {
                ctrl_key: true,
                ..Default::default()
            },
        ),
        (
            "m",
            Modifiers {
                meta_key: true,
                ..Default::default()
            },
        ),
        (
            "a",
            Modifiers {
                alt_key: true,
                ..Default::default()
            },
        ),
    ] {
        let router = Router::default();
        let el = router.mount(None).unwrap();
        router
            .listen(el, Kind::Click, Options::default(), move |_, ctx| {
                assert!(ctx.apply_controls(&format!("@control/?{field}p?di")));
            })
            .unwrap();
        let event = Event::new(
            Kind::Click,
            Data::Pointer(Pointer {
                modifiers,
                ..Default::default()
            }),
            true,
            true,
        )
        .unwrap();
        assert!(router.dispatch(el, &event).unwrap().default_prevented);
        assert!(!router.dispatch(el, &click()).unwrap().default_prevented);
    }
}
#[test]
fn malformed_control_is_atomic_and_uncancelable_remains_uncanceled() {
    let router = Router::default();
    let el = router.mount(None).unwrap();
    router
        .listen(el, Kind::Resize, Options::default(), |_, ctx| {
            for invalid in [
                "@control/ipx",
                "@control/i?",
                "@control/i!x",
                "@control/i?zsp",
                "@control/i?d!cp",
            ] {
                assert!(!ctx.apply_controls(invalid));
            }
            assert!(ctx.apply_controls("@control/p"));
            assert!(!ctx.event.default_prevented());
        })
        .unwrap();
    let called = Rc::new(Cell::new(false));
    let second = called.clone();
    router
        .listen(el, Kind::Resize, Options::default(), move |_, _| {
            second.set(true)
        })
        .unwrap();
    let event = Event::new(Kind::Resize, Data::Base, false, false).unwrap();
    assert!(!router.dispatch(el, &event).unwrap().default_prevented);
    assert!(called.get());
}

#[test]
fn event_path_preserves_duplicate_ids_without_exposing_handles() {
    let path = EventPath::from_event_json(r#"[1,["same","same",""]]"#).unwrap();
    assert_eq!(path.ids(), ["same", "same", ""]);
    assert_eq!(path.current_index(), 1);
    assert!(EventPath::from_event_json("[0,[]]").is_err());
    assert!(EventPath::from_event_json(r#"[1,["x"]]"#).is_err());
}

#[test]
fn projection_keeps_interface_prefix_and_dispatch_phase() {
    use ruvue_runtime::Value as V;
    let router = Router::default();
    let outer = router.mount(None).unwrap();
    let child = router.mount(Some(outer)).unwrap();
    router.set_id(child, Some("child")).unwrap();
    let event = click();
    let time = Rc::new(Cell::new(None));
    for (el, capture, phase) in [(outer, true, 1.), (child, false, 2.), (outer, false, 3.)] {
        let time = time.clone();
        router
            .listen(
                el,
                Kind::Click,
                Options {
                    capture,
                    ..Default::default()
                },
                move |router, ctx| {
                    if phase == 2. {
                        ctx.prevent_default();
                    }
                    let mut values = vec![V::String("prefix".into())];
                    router.project_common(ctx, &mut values);
                    let mut scalars = vec![];
                    router.project_listener(ctx, &mut scalars, false);
                    assert_eq!(scalars, &values[1..values.len() - 1]);
                    let V::Number(ms) = values[5] else {
                        panic!("missing timestamp")
                    };
                    assert!(ms >= 0.);
                    if let Some(last) = time.replace(Some(ms)) {
                        assert_eq!(ms, last);
                    }
                    assert_eq!(
                        values,
                        vec![
                            V::String("prefix".into()),
                            V::String("click".into()),
                            V::String("child".into()),
                            V::String(if phase == 2. { "child" } else { "" }.into()),
                            V::Number(phase),
                            V::Number(ms),
                            V::Bool(true),
                            V::Bool(true),
                            V::Bool(phase != 1.),
                            V::Bool(false),
                            V::Bool(true),
                            V::String(format!(r#"[{},["child",""]]"#, usize::from(phase != 2.))),
                        ]
                    );
                },
            )
            .unwrap();
    }
    assert!(router.dispatch(child, &event).unwrap().default_prevented);
}

#[test]
fn route_and_unmount() {
    let r = Router::default();
    let root = r.mount(None).unwrap();
    let child = r.mount(Some(root)).unwrap();
    let log = Rc::new(RefCell::new(vec![]));
    for (at, capture, n) in [
        (root, true, 1),
        (child, true, 2),
        (child, false, 3),
        (root, false, 4),
    ] {
        let log = log.clone();
        r.listen(
            at,
            Kind::Click,
            Options {
                capture,
                ..Default::default()
            },
            move |tree, c| {
                assert_eq!(c.composed_path(), [child, root]);
                assert_eq!(c.current_target, at);
                log.borrow_mut().push(n);
                if n == 3 {
                    tree.unmount(child);
                }
            },
        )
        .unwrap();
    }
    let outcome = r.dispatch(child, &click()).unwrap();
    assert!(!outcome.target_alive);
    assert_eq!(*log.borrow(), [1, 2, 3, 4]);
    assert_ne!(r.mount(Some(root)).unwrap(), child);
    assert_eq!(r.dispatch(child, &click()), Err(Error::Unmounted));
}
#[test]
fn nested_once_and_passive() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    r.listen(
        a,
        Kind::Click,
        Options {
            once: true,
            passive: true,
            ..Default::default()
        },
        move |tree, c| {
            c.prevent_default();
            assert!(!c.event.default_prevented());
            assert_eq!(tree.dispatch(a, c.event), Err(Error::Reentrant));
            tree.dispatch(a, &click()).unwrap();
        },
    )
    .unwrap();
    let n = Rc::new(Cell::new(0));
    let hits = n.clone();
    r.listen(a, Kind::Click, Options::default(), move |_, _| {
        hits.set(hits.get() + 1)
    })
    .unwrap();
    r.dispatch(a, &click()).unwrap();
    assert_eq!(n.get(), 2);
}
#[test]
fn stop_is_not_cancel() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    let b = r.mount(Some(a)).unwrap();
    let count = Rc::new(Cell::new(0));
    let n = count.clone();
    r.listen(b, Kind::Click, Options::default(), |_, c| {
        c.stop_propagation()
    })
    .unwrap();
    r.listen(b, Kind::Click, Options::default(), move |_, _| n.set(1))
        .unwrap();
    r.listen(a, Kind::Click, Options::default(), |_, _| panic!())
        .unwrap();
    assert!(!r.dispatch(b, &click()).unwrap().default_prevented);
    assert_eq!(count.get(), 1);
}
#[test]
fn dynamic_and_once_filter() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    let mut s = Site::default();
    s.bind(
        &r,
        a,
        "@keyup.enter.once",
        Handler::Typed("KeyboardEvent"),
        4,
        |_, _| panic!(),
    )
    .unwrap();
    r.dispatch(a, &key("Escape")).unwrap();
    r.dispatch(a, &key("Enter")).unwrap();
    s.bind(
        &r,
        a,
        "@click",
        Handler::Typed("PointerEvent"),
        6,
        |_, _| panic!(),
    )
    .unwrap();
    assert_eq!(
        s.bind(
            &r,
            a,
            "@keydown",
            Handler::Typed("PointerEvent"),
            7,
            |_, _| panic!()
        )
        .unwrap_err()
        .byte,
        7
    );
    r.dispatch(a, &click()).unwrap();
    s.bind(&r, a, "@keyup.enter.prevent", Handler::Any, 8, |_, _| {})
        .unwrap();
    assert!(r.dispatch(a, &key("Enter")).unwrap().default_prevented);
    assert!(s.clear(&r));
    assert!(!s.clear(&r));
}
#[test]
fn ordered_guards_and_rollback() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    let b = r.mount(Some(a)).unwrap();
    let mut site = Site::default();
    for (name, canceled) in [
        ("@click.self.prevent", false),
        ("@click.prevent.self", true),
    ] {
        site.bind(&r, a, name, Handler::Any, 0, |_, _| panic!())
            .unwrap();
        let state = Cell::new(0);
        let out = r
            .activate(
                b,
                &click(),
                || {
                    state.set(1);
                    Box::new(|| state.set(0))
                },
                || state.set(2),
            )
            .unwrap();
        assert_eq!(out.default_prevented, canceled);
        assert_eq!(state.get(), if canceled { 0 } else { 2 });
    }
}
#[test]
fn remove_during_dispatch() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    let token = Rc::new(Cell::new(None));
    let id = token.clone();
    r.listen(a, Kind::Click, Options::default(), move |tree, _| {
        assert!(tree.remove(a, id.get().unwrap()))
    })
    .unwrap();
    token.set(Some(
        r.listen(a, Kind::Click, Options::default(), |_, _| panic!())
            .unwrap(),
    ));
    r.dispatch(a, &click()).unwrap();
}
#[test]
fn invalid_payload() {
    assert!(matches!(
        Event::new(Kind::Click, Data::Base, true, true),
        Err(Error::WrongInterface)
    ));
    assert!(matches!(
        Event::new(Kind::Scroll, Data::Base, true, true),
        Err(Error::InvalidFlags)
    ));
}
#[test]
#[ignore = "release timing probe"]
fn cost() {
    let r = Router::default();
    let mut a = r.mount(None).unwrap();
    let n = Rc::new(Cell::new(0));
    for _ in 0..8 {
        a = r.mount(Some(a)).unwrap();
        let hits = n.clone();
        r.listen(a, Kind::Click, Options::default(), move |_, _| {
            hits.set(hits.get() + 1)
        })
        .unwrap();
    }
    let mut times = vec![];
    for _ in 0..101 {
        let t = std::time::Instant::now();
        for _ in 0..1000 {
            r.dispatch(a, &click()).unwrap();
        }
        times.push(t.elapsed().as_nanos() / 1000);
    }
    assert_eq!(n.get(), 808000);
    times.sort();
    println!(
        "ns per dispatch, 1000-event batch averages: median {}, p95 {}",
        times[50], times[95]
    );
}

#[test]
fn non_bubbling_and_immediate_stop() {
    let r = Router::default();
    let root = r.mount(None).unwrap();
    let child = r.mount(Some(root)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for (element, capture) in [(root, true), (root, false), (child, false), (child, false)] {
        let log = log.clone();
        r.listen(
            element,
            Kind::Focus,
            Options {
                capture,
                ..Default::default()
            },
            move |_, c| {
                log.borrow_mut().push(c.phase);
                c.prevent_default();
                if element == child {
                    c.stop_immediate_propagation()
                }
            },
        )
        .unwrap();
    }
    let e = Event::new(
        Kind::Focus,
        Data::Focus {
            related_target: None,
        },
        false,
        false,
    )
    .unwrap();
    assert!(!r.dispatch(child, &e).unwrap().default_prevented);
    assert_eq!(*log.borrow(), [Phase::Capture, Phase::Target]);
}
#[test]
fn new_listener_waits_until_next_phase() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    let hits = Rc::new(Cell::new(0));
    let n = hits.clone();
    r.listen(
        a,
        Kind::Click,
        Options {
            capture: true,
            ..Default::default()
        },
        move |r, _| {
            let n = n.clone();
            r.listen(a, Kind::Click, Options::default(), move |_, _| {
                n.set(n.get() + 1)
            })
            .unwrap();
            r.listen(
                a,
                Kind::Click,
                Options {
                    capture: true,
                    ..Default::default()
                },
                |_, _| panic!(),
            )
            .unwrap();
        },
    )
    .unwrap();
    r.dispatch(a, &click()).unwrap();
    assert_eq!(hits.get(), 1);
}
#[test]
fn component_emit_has_no_native_path() {
    let payload = [serde_json::json!(42), serde_json::json!(true)];
    assert_eq!(Call::Method.arguments(&payload), payload);
    assert_eq!(
        Call::ExplicitEvent.arguments(&payload),
        [serde_json::json!(42)]
    );
    assert!(Call::ExplicitEmpty.arguments(&payload).is_empty());
}

#[test]
fn capture_transfer_and_deactivation() {
    use Kind::{Gotpointercapture, Lostpointercapture, Pointercancel, Pointerdown, Pointermove};
    let r = Router::default();
    let root = r.mount(None).unwrap();
    let a = r.mount(Some(root)).unwrap();
    let b = r.mount(Some(root)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for kind in [
        Pointerdown,
        Pointermove,
        Pointercancel,
        Gotpointercapture,
        Lostpointercapture,
    ] {
        let log = log.clone();
        r.listen(root, kind, Options::default(), move |_, c| {
            log.borrow_mut().push((kind, c.target()))
        })
        .unwrap();
    }
    let edge = |hit, kind, pointer_id| {
        r.pointer_edge(
            hit,
            kind,
            Pointer {
                pointer_id,
                buttons: 1,
                pointer_type: "touch",
                ..Default::default()
            },
        )
        .unwrap()
    };
    edge(a, Pointerdown, 1);
    edge(b, Pointerdown, 2);
    assert!(r.has_pointer_capture(a, 1) && r.has_pointer_capture(b, 2));
    edge(b, Pointermove, 1);
    r.set_pointer_capture(b, 1).unwrap();
    edge(a, Pointermove, 1);
    r.release_pointer_capture(a, 2).unwrap();
    assert!(r.has_pointer_capture(b, 2));
    edge(a, Pointermove, 2);
    r.cancel_pointers();
    assert_eq!(r.set_pointer_capture(a, 1), Err(Error::InactivePointer));
    assert_eq!(
        *log.borrow(),
        vec![
            (Pointerdown, a),
            (Pointerdown, b),
            (Gotpointercapture, a),
            (Pointermove, a),
            (Lostpointercapture, a),
            (Gotpointercapture, b),
            (Pointermove, b),
            (Gotpointercapture, b),
            (Pointermove, b),
            (Pointercancel, b),
            (Lostpointercapture, b),
            (Pointercancel, b),
            (Lostpointercapture, b)
        ]
    );
}
#[test]
fn capture_cannot_follow_recycled_node() {
    let r = Router::default();
    let root = r.mount(None).unwrap();
    let old = r.mount(Some(root)).unwrap();
    let p = Pointer {
        buttons: 1,
        ..Default::default()
    };
    r.pointer_edge(old, Kind::Pointerdown, p).unwrap();
    r.set_pointer_capture(old, 0).unwrap();
    r.pointer_edge(root, Kind::Pointermove, p).unwrap();
    let lost = Rc::new(Cell::new(false));
    let seen = lost.clone();
    r.listen(
        root,
        Kind::Lostpointercapture,
        Options::default(),
        move |_, c| seen.set(c.target() == root),
    )
    .unwrap();
    r.unmount(old);
    let new = r.mount(Some(root)).unwrap();
    assert!(!r.has_pointer_capture(new, 0));
    assert_eq!(r.set_pointer_capture(old, 0), Err(Error::Unmounted));
    r.pointer_edge(new, Kind::Pointerup, Pointer::default())
        .unwrap();
    assert!(lost.get());
}

#[test]
fn every_registered_interface_can_dispatch() {
    let tree = Router::default();
    let root = tree.mount(None).unwrap();
    let p = Pointer::default();
    let mut count = 0;
    for spec in ruvue_view::events::ALL {
        let kind = Kind::parse(spec.name).unwrap();
        assert!(!spec.core_payloads().is_empty(), "{}", spec.name);
        for ty in spec.core_payloads() {
            let data = match *ty {
                "Event" => Data::Base,
                "PointerEvent" => Data::Pointer(p),
                "MouseEvent" => Data::Mouse(p),
                "WheelEvent" => Data::Wheel {
                    mouse: p,
                    delta: [0., 1., 0.],
                    mode: DeltaMode::Line,
                },
                "KeyboardEvent" => key("a").data().clone(),
                "FocusEvent" => Data::Focus {
                    related_target: None,
                },
                "InputEvent" => Data::Input {
                    target_value: Some("".into()),
                    data: Some("中".into()),
                    input_type: "insertText".into(),
                    is_composing: false,
                },
                "CompositionEvent" => Data::Composition("中".into()),
                "ClipboardEvent" => Data::Clipboard(Transfer::default()),
                "SubmitEvent" => Data::Submit { submitter: None },
                "FormDataEvent" => Data::FormData(FormData::default()),
                "ToggleEvent" => Data::Toggle {
                    old_state: ToggleState::Closed,
                    new_state: ToggleState::Open,
                    source: None,
                },
                "DragEvent" => Data::Drag {
                    mouse: p,
                    transfer: Transfer::default(),
                },
                "TransitionEvent" => Data::Transition {
                    property_name: "opacity".into(),
                    elapsed_time: 0.,
                    pseudo_element: String::new(),
                },
                "AnimationEvent" => Data::Animation {
                    animation_name: "fade".into(),
                    elapsed_time: 0.,
                    pseudo_element: String::new(),
                },
                _ => panic!("{ty}"),
            };
            let ev = Event::new(
                kind,
                data,
                matches!(spec.bubbles, Flag::Yes),
                matches!(spec.cancelable, Flag::Yes),
            )
            .unwrap();
            assert!(!ev.is_trusted());
            assert!(tree.dispatch(root, &ev).unwrap().target_alive);
            count += 1;
        }
    }
    assert_eq!(count, 69);
}

#[test]
fn boundary_events_keep_the_common_ancestor_and_report_the_opposite_target() {
    use Kind::*;
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let a = router.mount(Some(root)).unwrap();
    let b = router.mount(Some(root)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for node in [root, a, b] {
        for kind in [
            Pointerout,
            Pointerleave,
            Pointerover,
            Pointerenter,
            Mouseout,
            Mouseleave,
            Mouseover,
            Mouseenter,
        ] {
            let log = log.clone();
            router
                .listen(node, kind, Options::default(), move |_, c| {
                    let (Data::Pointer(p) | Data::Mouse(p)) = c.event.data() else {
                        panic!()
                    };
                    log.borrow_mut()
                        .push((kind, node, c.target(), p.related_target));
                })
                .unwrap();
        }
    }
    let p = Pointer {
        pointer_type: "mouse",
        pointer_id: 1,
        ..Default::default()
    };
    router.pointer_boundary(Some(a), Some(a), p);
    assert!(log.borrow().is_empty());
    router.pointer_boundary(Some(a), Some(b), p);
    let mut expected = Vec::new();
    for [out, leave, over, enter] in [
        [Pointerout, Pointerleave, Pointerover, Pointerenter],
        [Mouseout, Mouseleave, Mouseover, Mouseenter],
    ] {
        expected.extend([
            (out, a, a, Some(b)),
            (out, root, a, Some(b)),
            (leave, a, a, Some(b)),
            (over, b, b, Some(a)),
            (over, root, b, Some(a)),
            (enter, b, b, Some(a)),
        ]);
    }
    assert_eq!(*log.borrow(), expected);
    log.borrow_mut().clear();
    router.pointer_boundary(
        Some(b),
        None,
        Pointer {
            pointer_type: "touch",
            pointer_id: 2,
            ..p
        },
    );
    assert_eq!(
        *log.borrow(),
        [
            (Pointerout, b, b, None),
            (Pointerout, root, b, None),
            (Pointerleave, b, b, None),
            (Pointerleave, root, root, None)
        ]
    );
}

#[test]
fn clipboard_authority_is_scoped_to_the_current_dispatch() {
    let r = Router::default();
    let parent = r.mount(None).unwrap();
    let field = r.mount(Some(parent)).unwrap();
    r.listen(field, Kind::Paste, Options::default(), |_, c| {
        assert_eq!(c.paste_text(), Some("incoming"));
        assert!(!c.set_clipboard_text("forbidden"));
        c.prevent_default();
    })
    .unwrap();
    r.listen(field, Kind::Cut, Options::default(), move |r, c| {
        assert_eq!(c.paste_text(), None);
        assert!(c.set_clipboard_text("first"));
        assert_eq!(
            r.clipboard(field, ClipboardAction::Paste("incoming")),
            Ok(ClipboardDecision::Cancel)
        );
        c.prevent_default();
    })
    .unwrap();
    r.listen(parent, Kind::Cut, Options::default(), |_, c| {
        assert!(c.set_clipboard_text("final"));
    })
    .unwrap();
    assert_eq!(
        r.clipboard(field, ClipboardAction::Cut),
        Ok(ClipboardDecision::Write("final".into()))
    );
    r.listen(
        field,
        Kind::Copy,
        Options {
            passive: true,
            once: true,
            ..Default::default()
        },
        |_, c| {
            assert!(c.set_clipboard_text("ignored"));
            c.prevent_default();
        },
    )
    .unwrap();
    assert_eq!(
        r.clipboard(field, ClipboardAction::Copy),
        Ok(ClipboardDecision::Default)
    );
    r.listen(
        field,
        Kind::Copy,
        Options {
            once: true,
            ..Default::default()
        },
        |_, c| {
            assert!(!c.set_clipboard_text("synthetic"));
        },
    )
    .unwrap();
    r.dispatch(
        field,
        &Event::new(Kind::Copy, Data::Clipboard(Transfer::default()), true, true).unwrap(),
    )
    .unwrap();
    r.listen(field, Kind::Copy, Options::default(), move |r, c| {
        assert!(c.set_clipboard_text("stale"));
        c.prevent_default();
        r.unmount(field);
    })
    .unwrap();
    assert_eq!(
        r.clipboard(field, ClipboardAction::Copy),
        Ok(ClipboardDecision::Cancel)
    );
}

#[test]
fn checkbox_capture_sees_provisional_state_and_cancel_restores_both_properties() {
    let r = Router::default();
    let root = r.mount(None).unwrap();
    let input = r.mount(Some(root)).unwrap();
    let initial = CheckboxState {
        checked: false,
        indeterminate: true,
    };
    let preview = CheckboxState {
        checked: true,
        indeterminate: false,
    };
    r.set_checkbox(input, initial).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for (kind, capture) in [
        (Kind::Click, true),
        (Kind::Click, false),
        (Kind::Input, false),
        (Kind::Change, false),
    ] {
        let log = log.clone();
        r.listen(
            root,
            kind,
            Options {
                capture,
                ..Default::default()
            },
            move |tree, c| {
                assert_eq!(tree.checkbox(c.target()), Some(preview));
                log.borrow_mut().push(kind);
            },
        )
        .unwrap();
    }
    r.listen(
        input,
        Kind::Click,
        Options {
            once: true,
            ..Default::default()
        },
        |_, c| c.prevent_default(),
    )
    .unwrap();
    assert!(r.click(input, &click()).unwrap().default_prevented);
    assert_eq!(r.checkbox(input), Some(initial));
    assert_eq!(*log.borrow(), [Kind::Click, Kind::Click]);
    log.borrow_mut().clear();
    assert!(!r.click(input, &click()).unwrap().default_prevented);
    assert_eq!(r.checkbox(input), Some(preview));
    assert_eq!(
        *log.borrow(),
        [Kind::Click, Kind::Click, Kind::Input, Kind::Change]
    );
    assert_eq!(r.checkbox(root), None);
}
#[test]
fn checkbox_unmounted_during_input_does_not_send_change_to_replacement() {
    let r = Router::default();
    let el = r.mount(None).unwrap();
    r.set_checkbox(
        el,
        CheckboxState {
            checked: false,
            indeterminate: false,
        },
    )
    .unwrap();
    r.listen(el, Kind::Input, Options::default(), move |tree, _| {
        tree.unmount(el);
    })
    .unwrap();
    r.listen(el, Kind::Change, Options::default(), |_, _| {
        panic!("late change")
    })
    .unwrap();
    assert!(!r.click(el, &click()).unwrap().target_alive);
    assert_eq!(r.checkbox(el), None);
}

#[test]
fn radio_pre_activation_is_exclusive_and_cancel_restores_only_live_peers() {
    let tree = Router::default();
    let root = tree.mount(None).unwrap();
    let [first, next, other] = [(); 3].map(|_| tree.mount(Some(root)).unwrap());
    tree.set_radio(first, "form1:pick".into(), true).unwrap();
    tree.set_radio(next, "form1:pick".into(), false).unwrap();
    tree.set_radio(other, "form2:pick".into(), true).unwrap();
    let changes = Rc::new(Cell::new(0));
    let count = changes.clone();
    tree.listen(root, Kind::Change, Options::default(), move |_, _| {
        count.set(count.get() + 1)
    })
    .unwrap();
    tree.listen(
        root,
        Kind::Click,
        Options {
            capture: true,
            once: true,
            ..Default::default()
        },
        move |r, c| {
            assert_eq!(r.radio_checked(first), Some(false));
            assert_eq!(r.radio_checked(next), Some(true));
            assert_eq!(r.radio_checked(other), Some(true));
            c.prevent_default();
        },
    )
    .unwrap();
    tree.click(next, &click()).unwrap();
    assert_eq!(tree.radio_checked(first), Some(true));
    assert_eq!(tree.radio_checked(next), Some(false));
    tree.click(first, &click()).unwrap();
    assert_eq!(changes.get(), 0);
    tree.listen(
        next,
        Kind::Click,
        Options {
            once: true,
            ..Default::default()
        },
        move |r, c| {
            r.unmount(first);
            c.prevent_default();
        },
    )
    .unwrap();
    tree.click(next, &click()).unwrap();
    assert_eq!(tree.radio_checked(first), None);
    assert_eq!(tree.radio_checked(next), Some(false));
    tree.click(next, &click()).unwrap();
    tree.click(next, &click()).unwrap();
    assert_eq!(changes.get(), 1);
    assert_eq!(tree.radio_checked(other), Some(true));
}

#[test]
fn select_notifications_bubble_with_the_live_value_and_are_not_cancelable() {
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let select = router.mount(Some(parent)).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    for kind in [Kind::Input, Kind::Change] {
        let log = Rc::clone(&seen);
        router
            .listen(parent, kind, Options::default(), move |_, ctx| {
                assert_eq!(ctx.target(), select);
                assert_eq!(ctx.current_target, parent);
                let Data::SelectValue(value) = ctx.event.data() else {
                    panic!("missing option value")
                };
                log.borrow_mut().push((ctx.event.kind(), value.clone()));
                ctx.prevent_default();
            })
            .unwrap();
        let event = Event::new(kind, Data::SelectValue("".into()), true, false).unwrap();
        assert!(!router.dispatch(select, &event).unwrap().default_prevented);
    }
    assert_eq!(
        *seen.borrow(),
        [(Kind::Input, String::new()), (Kind::Change, String::new())]
    );
    assert!(matches!(
        Event::new(Kind::Click, Data::SelectValue("x".into()), true, true),
        Err(Error::WrongInterface)
    ));
}

#[test]
fn formdata_preserves_order_and_shares_mutations_during_bubbling() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let form = router.mount(Some(root)).unwrap();
    let other = router.mount(None).unwrap();
    router
        .listen(form, Kind::Formdata, Options::default(), move |r, ctx| {
            assert!(matches!(
                r.construct_form_data(form, []),
                Err(Error::Reentrant)
            ));
            assert!(r.construct_form_data(other, []).is_ok());
            ctx.prevent_default();
            let Data::FormData(data) = ctx.event.data() else {
                panic!()
            };
            assert_eq!(data.get_all("tag"), ["a", "b"]);
            assert_eq!(data.get("tag").as_deref(), Some("a"));
            assert!(!format!("{data:?}").contains("sensitive"));
            data.set("tag", "chosen");
            data.append("tag", "end");
            data.delete("password");
        })
        .unwrap();
    router
        .listen(root, Kind::Formdata, Options::default(), |_, ctx| {
            let Data::FormData(data) = ctx.event.data() else {
                panic!()
            };
            assert!(!data.has("password"));
            assert!(data.has("empty"));
            assert_eq!(data.get_all("tag"), ["chosen", "end"]);
            data.set("extra", "yes");
        })
        .unwrap();
    for _ in 0..2 {
        let pairs = [
            ("tag", "a"),
            ("empty", ""),
            ("tag", "b"),
            ("password", "sensitive"),
        ];
        let data = router
            .construct_form_data(form, pairs.map(|(k, v)| (k.into(), v.into())))
            .unwrap();
        assert_eq!(
            data.entries(),
            [
                ("tag", "chosen"),
                ("empty", ""),
                ("tag", "end"),
                ("extra", "yes")
            ]
            .map(|(k, v)| (String::from(k), String::from(v)))
        );
    }
}

#[test]
fn drag_data_preserves_order_and_redacts_protected_phases() {
    let r = Router::default();
    let el = r.mount(None).unwrap();
    let d = DragSession::new(Transfer {
        files: vec!["private/secret.txt".into()],
        ..Default::default()
    });
    r.listen(el, Kind::Dragstart, Options::default(), |_, ctx| {
        let store = ctx.data_transfer().unwrap();
        assert_eq!(store.effect_allowed(), "uninitialized");
        assert!(store.set_data("Text", "A"));
        assert!(store.set_data("URL", "# link\r\nhttps://example.org/"));
        assert!(store.set_data("TEXT/PLAIN", "B"));
        assert_eq!(store.types(), ["text/plain", "text/uri-list", "Files"]);
        assert_eq!(store.get_data("url"), "https://example.org/");
        assert!(store.clear_data(Some("uRL")));
        assert_eq!(store.types(), ["text/plain", "Files"]);
        assert!(store.clear_data(None));
        assert_eq!(store.types(), ["Files"]);
        assert!(store.set_data("text", "sensitive"));
        assert!(store.set_effect_allowed("linkMove"));
        assert!(!store.set_effect_allowed("uninitialized"));
        assert!(!store.set_effect_allowed("invalid"));
    })
    .unwrap();
    for kind in [
        Kind::Dragstart,
        Kind::Drag,
        Kind::Dragenter,
        Kind::Dragover,
        Kind::Drop,
        Kind::Dragend,
    ] {
        r.listen(el, kind, Options::default(), move |_, ctx| {
            let store = ctx.data_transfer().unwrap();
            let encoded = store.event_json();
            assert!(!encoded.contains("secret.txt"));
            let data = DataTransfer::from_event_json(&encoded).unwrap();
            assert_eq!(data.types().collect::<Vec<_>>(), ["text/plain", "Files"]);
            assert_eq!(
                data.get_data("TEXT"),
                if matches!(kind, Kind::Drop | Kind::Dragstart) {
                    "sensitive"
                } else {
                    ""
                }
            );
            assert_eq!(data.effect_allowed, "linkMove");
            if kind != Kind::Dragstart {
                assert!(!store.set_effect_allowed("copy"));
                assert!(!store.clear_data(None));
                assert!(!store.set_data("text", "changed"));
            }
            if kind == Kind::Dragover {
                assert!(store.set_drop_effect("move"));
                assert!(!store.set_drop_effect("all"));
                ctx.prevent_default();
            }
            if kind == Kind::Drop {
                ctx.prevent_default();
            }
            if matches!(kind, Kind::Drop | Kind::Dragend) {
                assert_eq!(data.drop_effect, "move");
            }
        })
        .unwrap();
        assert!(d.dispatch(&r, el, kind, Pointer::default()).unwrap());
    }
}

#[test]
fn rejected_dragover_resets_the_previous_operation() {
    let r = Router::default();
    let el = r.mount(None).unwrap();
    let d = DragSession::default();
    r.listen(
        el,
        Kind::Dragover,
        Options {
            once: true,
            ..Default::default()
        },
        |_, ctx| ctx.prevent_default(),
    )
    .unwrap();
    assert!(
        d.dispatch(&r, el, Kind::Dragover, Pointer::default())
            .unwrap()
    );
    assert_eq!(d.operation(), "copy");
    assert!(
        !d.dispatch(&r, el, Kind::Dragover, Pointer::default())
            .unwrap()
    );
    assert_eq!(d.operation(), "none");
}

#[test]
fn window_resize_is_a_plain_non_bubbling_event() {
    let spec = Kind::Resize.spec();
    assert_eq!(spec.interface, "Event");
    assert!(!spec.has_field("detail"));
    assert!(Event::new(Kind::Resize, Data::Base, false, false).is_ok());
    assert!(Event::new(Kind::Resize, Data::Base, true, false).is_err());
    assert!(Event::new(Kind::Resize, Data::Base, false, true).is_err());
}

#[test]
fn derived_pointer_events_do_not_replay_motion() {
    use Kind::*;
    let r = Router::default();
    let root = r.mount(None).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for k in [
        Pointerover,
        Pointermove,
        Gotpointercapture,
        Lostpointercapture,
        Pointercancel,
    ] {
        let log = log.clone();
        r.listen(root, k, Options::default(), move |_, c| {
            let Data::Pointer(p) = c.event.data() else {
                unreachable!()
            };
            log.borrow_mut().push((k, p.movement_x, p.movement_y));
        })
        .unwrap();
    }
    let mut p = Pointer {
        pointer_id: 7,
        pointer_type: "touch",
        buttons: 1,
        ..Default::default()
    };
    r.pointer_edge(root, Pointerdown, p).unwrap();
    p.movement_x = -2.;
    p.movement_y = 5.;
    r.pointer_boundary(None, Some(root), p);
    r.pointer_edge(root, Pointermove, p).unwrap();
    r.cancel_pointers();
    assert_eq!(
        &*log.borrow(),
        &[
            (Pointerover, 0., 0.),
            (Gotpointercapture, 0., 0.),
            (Pointermove, -2., 5.),
            (Pointercancel, 0., 0.),
            (Lostpointercapture, 0., 0.)
        ]
    );
}
