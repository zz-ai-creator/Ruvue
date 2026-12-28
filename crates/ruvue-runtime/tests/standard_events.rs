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
            location: 0,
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
fn script_path_uses_mounts_for_duplicate_ids_without_rounding_u64() {
    use ruvue_runtime::Value as V;
    let router = Router::default();
    let outer = router.mount(None).unwrap();
    let child = router.mount(Some(outer)).unwrap();
    for (el, instance) in [(child, u64::MAX), (outer, u64::MAX - 1)] {
        router.set_id(el, Some("same")).unwrap();
        router.set_instance(el, instance).unwrap();
    }
    let invoked = Rc::new(Cell::new(false));
    let seen = invoked.clone();
    router
        .listen(
            outer,
            Kind::Click,
            Options::default(),
            move |router, ctx| {
                let mut script = vec![];
                router.project_script_listener(ctx, &mut script, true);
                assert_eq!(
                    script.last(),
                    Some(&V::String(
                        r#"[1,["same","same"],["18446744073709551615","18446744073709551614"]]"#
                            .into()
                    ))
                );
                seen.set(true);
            },
        )
        .unwrap();
    router.dispatch(child, &click()).unwrap();
    assert!(invoked.get());
}

#[test]
fn script_path_indexes_every_listener_across_decimal_and_inline_boundaries() {
    let router = Router::default();
    let calls = Rc::new(Cell::new(0));
    let mut parent = None;
    for index in (0..=100).rev() {
        let node = router.mount(parent).unwrap();
        parent = Some(node);
        router.set_id(node, Some(&format!("row-{index}"))).unwrap();
        let seen = calls.clone();
        router
            .listen(node, Kind::Click, Options::default(), move |r, ctx| {
                let mut args = vec![];
                r.project_script_listener(ctx, &mut args, true);
                let Some(ruvue_runtime::Value::String(json)) = args.last() else {
                    panic!("missing composed path");
                };
                let (at, ids, keys): (usize, Vec<String>, Vec<Option<String>>) =
                    serde_json::from_str(json).unwrap();
                assert_eq!(at, index);
                assert_eq!(at, seen.get());
                assert_eq!(ids[at], format!("row-{index}"));
                assert_eq!(keys.len(), ids.len());
                seen.set(at + 1);
            })
            .unwrap();
    }
    router.dispatch(parent.unwrap(), &click()).unwrap();
    assert_eq!(calls.get(), 101);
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
fn physical_key_location_is_independent_of_key_names_and_modifiers() {
    for (code, expected) in [
        ("ShiftLeft", 1),
        ("ControlRight", 2),
        ("SuperLeft", 1),
        ("SuperRight", 2),
        ("MetaLeft", 1),
        ("MetaRight", 2),
        ("AltRight", 2),
        ("Numpad4", 3),
        ("NumpadEnter", 3),
        ("NumpadParenLeft", 3),
        ("ArrowLeft", 0),
        ("ArrowRight", 0),
        ("KeyA", 0),
        ("NumpadInvalid", 0),
        ("", 0),
    ] {
        assert_eq!(Key::physical_location(code), expected, "{code}");
    }
}

#[test]
fn vue_keyboard_names_and_aliases() {
    let cases: Vec<(String, String, bool)> =
        serde_json::from_str(include_str!("key_filters.json")).unwrap();
    let router = Router::default();
    let target = router.mount(None).unwrap();
    for (modifier, value, expected) in cases {
        let mut site = Site::default();
        let attr = format!("@keyup.{modifier}.prevent");
        site.bind(&router, target, &attr, Handler::Any, 0, |_, _| {})
            .unwrap();
        let result = router.dispatch(target, &key(&value)).unwrap();
        assert_eq!(result.default_prevented, expected, "{attr} {value:?}");
        assert!(site.clear(&router));
    }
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
                    || state.set(0)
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
    for spec in ruvue_web::events::ALL {
        let kind = Kind::parse(spec.name).unwrap();
        assert!(!spec.core_payloads().is_empty(), "{}", spec.name);
        for ty in spec.core_payloads() {
            let data = match *ty {
                "Event" => Data::Base,
                "PointerEvent" => Data::Pointer(p),
                "TouchEvent" => Data::Touch(Box::default()),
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
            let hits = Rc::new(Cell::new(0));
            let seen = hits.clone();
            let token = tree
                .listen(root, kind, Options::default(), move |_, ctx| {
                    assert_eq!(ctx.event.kind(), kind);
                    seen.set(seen.get() + 1);
                })
                .unwrap();
            assert!(tree.dispatch(root, &ev).unwrap().target_alive);
            assert_eq!(hits.get(), 1, "{} ({ty})", spec.name);
            assert!(tree.remove(root, token));
            count += 1;
        }
    }
    assert_eq!(count, 77);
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
fn canceled_radio_activation_uses_the_current_group_of_both_controls() {
    for move_peer in [false, true] {
        let tree = Router::default();
        let root = tree.mount(None).unwrap();
        let [previous, target, sibling] = [(); 3].map(|_| tree.mount(Some(root)).unwrap());
        tree.set_radio(previous, "old".into(), true).unwrap();
        tree.set_radio(target, "old".into(), false).unwrap();
        tree.set_radio(sibling, "new".into(), true).unwrap();
        tree.listen(target, Kind::Click, Options::default(), move |r, c| {
            assert_eq!(r.radio_checked(previous), Some(false));
            assert_eq!(r.radio_checked(target), Some(true));
            r.set_radio(target, "new".into(), true).unwrap();
            if move_peer {
                r.set_radio(previous, "new".into(), false).unwrap();
            }
            c.prevent_default();
        })
        .unwrap();
        assert!(tree.click(target, &click()).unwrap().default_prevented);
        assert_eq!(tree.radio_checked(previous), Some(move_peer));
        assert_eq!(tree.radio_checked(target), Some(false));
        assert_eq!(tree.radio_checked(sibling), Some(false));
    }
}

#[test]
fn canceled_radio_click_does_not_reselect_a_peer_that_changed_group() {
    let tree = Router::default();
    let root = tree.mount(None).unwrap();
    let [first, next, other] = [(); 3].map(|_| tree.mount(Some(root)).unwrap());
    tree.set_radio(first, "pick".into(), true).unwrap();
    tree.set_radio(next, "pick".into(), false).unwrap();
    tree.set_radio(other, "other".into(), true).unwrap();
    tree.listen(next, Kind::Click, Options::default(), move |r, c| {
        assert_eq!(r.radio_checked(next), Some(true));
        r.set_radio(first, "other".into(), false).unwrap();
        c.prevent_default();
    })
    .unwrap();
    assert!(tree.click(next, &click()).unwrap().default_prevented);
    assert_eq!(tree.radio_checked(first), Some(false));
    assert_eq!(tree.radio_checked(next), Some(false));
    assert_eq!(tree.radio_checked(other), Some(true));
    // Returning the peer to its old group must not reveal a stale selection.
    tree.set_radio(first, "pick".into(), false).unwrap();
    assert_eq!(tree.radio_checked(first), Some(false));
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

#[test]
fn listener_free_dispatch_preserves_event_state_and_global_capture() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let leaf = (0..40).fold(root, |parent, _| router.mount(Some(parent)).unwrap());
    let event = click();
    assert!(!router.dispatch(leaf, &event).unwrap().default_prevented);
    // Remove the only listener before nested dispatch. The event is still active.
    router
        .listen(
            leaf,
            Kind::Click,
            Options {
                once: true,
                ..Default::default()
            },
            move |r, ctx| {
                assert_eq!(r.dispatch(leaf, ctx.event), Err(Error::Reentrant));
                ctx.prevent_default();
            },
        )
        .unwrap();
    assert!(router.dispatch(leaf, &event).unwrap().default_prevented);
    assert!(router.dispatch(leaf, &event).unwrap().default_prevented);
    let window = router.environment_target(true);
    router
        .listen(
            window,
            Kind::Click,
            Options {
                capture: true,
                once: true,
                ..Default::default()
            },
            move |_, ctx| {
                assert_eq!(ctx.phase, Phase::Capture);
                assert_eq!(ctx.target(), leaf);
                ctx.prevent_default();
            },
        )
        .unwrap();
    assert!(router.dispatch(leaf, &click()).unwrap().default_prevented);
    assert!(!router.dispatch(leaf, &click()).unwrap().default_prevented);
    assert!(router.unmount(root));
    assert_eq!(router.dispatch(leaf, &event), Err(Error::Unmounted));
}

#[test]
fn load_stops_at_document_for_dispatch_and_listener_queries() {
    let router = Router::default();
    let leaf = router.mount(None).unwrap();
    let window = router.environment_target(true);
    let doc = router.environment_target(false);
    for capture in [false, true] {
        router
            .listen(
                window,
                Kind::Load,
                Options {
                    capture,
                    ..Default::default()
                },
                |_, _| panic!("load reached Window"),
            )
            .unwrap();
    }
    assert!(!router.listens_on_path(leaf, &[Kind::Load]));
    let seen = Rc::new(Cell::new(0));
    let calls = Rc::clone(&seen);
    router
        .listen(leaf, Kind::Load, Options::default(), move |r, c| {
            assert_eq!(c.phase, Phase::Target);
            assert_eq!(r.only_listener(c), calls.get() == 0);
            calls.set(calls.get() + 1);
        })
        .unwrap();
    router
        .dispatch(
            leaf,
            &Event::new(Kind::Load, Data::Base, false, false).unwrap(),
        )
        .unwrap();
    let calls = Rc::clone(&seen);
    router
        .listen(doc, Kind::Load, Options::default(), move |_, c| {
            assert_eq!(c.phase, Phase::Bubble);
            calls.set(calls.get() + 1);
        })
        .unwrap();
    router
        .dispatch(
            leaf,
            &Event::custom(
                "load",
                (),
                EventInit {
                    bubbles: true,
                    ..Default::default()
                },
            ),
        )
        .unwrap();
    assert_eq!(seen.get(), 3);
}

#[test]
fn capture_can_register_on_a_later_node_of_the_same_snapshot() {
    for global in [false, true] {
        let router = Router::default();
        let mut parent = None;
        for _ in 0..35 {
            parent = Some(router.mount(parent).unwrap());
        }
        let root = parent.unwrap();
        let middle = router.mount(Some(root)).unwrap();
        let leaf = router.mount(Some(middle)).unwrap();
        let source = if global {
            router.environment_target(true)
        } else {
            root
        };
        let trace = Rc::new(RefCell::new(String::new()));
        let calls = trace.clone();
        router
            .listen(leaf, Kind::Click, Options::default(), move |_, _| {
                calls.borrow_mut().push('B')
            })
            .unwrap();
        let capture = Options {
            capture: true,
            once: true,
            ..Default::default()
        };
        let calls = trace.clone();
        router
            .listen(source, Kind::Click, capture, move |r, c| {
                assert_eq!(c.phase, Phase::Capture);
                calls.borrow_mut().push('C');
                for (node, phase, ch) in [(middle, Phase::Capture, 'M'), (leaf, Phase::Target, 'T')]
                {
                    let log = calls.clone();
                    r.listen(
                        node,
                        Kind::Click,
                        Options {
                            capture: true,
                            once: true,
                            ..Default::default()
                        },
                        move |_, ctx| {
                            assert_eq!(ctx.phase, phase);
                            log.borrow_mut().push(ch);
                        },
                    )
                    .unwrap();
                }
            })
            .unwrap();
        router.dispatch(leaf, &click()).unwrap();
        router.dispatch(leaf, &click()).unwrap();
        assert_eq!(&*trace.borrow(), "CMTBB");
    }
}

#[test]
fn document_bubble_rechecks_subscriptions_and_respects_detached_paths() {
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let child = router.mount(Some(parent)).unwrap();
    let seen = Rc::new(Cell::new(0));
    let log = seen.clone();
    router
        .listen(
            child,
            Kind::Click,
            Options {
                once: true,
                ..Default::default()
            },
            move |r, c| {
                let doc = r.environment_target(false);
                let count = log.clone();
                r.listen(doc, Kind::Click, Options::default(), move |_, ctx| {
                    assert_eq!(ctx.phase, Phase::Bubble);
                    assert_eq!(ctx.target(), child);
                    count.set(count.get() + 1);
                })
                .unwrap();
                assert!(!r.only_listener(c));
            },
        )
        .unwrap();
    router.dispatch(child, &click()).unwrap();
    assert_eq!(seen.get(), 1);
    assert!(router.listens_on_path(child, &[Kind::Click]));
    router.set_disabled_control(parent, true).unwrap();
    router.click(child, &click()).unwrap();
    assert_eq!(seen.get(), 1);
    router.dispatch(child, &click()).unwrap();
    assert_eq!(seen.get(), 2);
    router.detach_branch(child, &[child].into_iter().collect());
    assert!(!router.listens_on_path(child, &[Kind::Click]));
    router.dispatch(child, &click()).unwrap();
    assert_eq!(seen.get(), 2);
}

#[test]
fn compatibility_mouse_edges_stop_before_disabled_ancestors() {
    for kind in [Kind::Mousedown, Kind::Mouseup] {
        let router = Router::default();
        let doc = router.environment_target(false);
        let outer = router.mount(None).unwrap();
        let button = router.mount(Some(outer)).unwrap();
        let svg = router.mount(Some(button)).unwrap();
        let path = router.mount(Some(svg)).unwrap();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let event = || Event::new(kind, Data::Mouse(Pointer::default()), true, true).unwrap();
        for at in [doc, outer, button, svg, path] {
            for capture in [true, false] {
                let seen = seen.clone();
                router
                    .listen(
                        at,
                        kind,
                        Options {
                            capture,
                            ..Default::default()
                        },
                        move |_, ctx| {
                            seen.borrow_mut().push(at);
                            if ctx.composed_path() == [path, svg] && at == path && !capture {
                                ctx.prevent_default();
                            }
                        },
                    )
                    .unwrap();
            }
        }
        router.set_disabled_control(button, true).unwrap();
        let skipped = router.mouse_button(button, &event()).unwrap();
        assert!(skipped.target_alive && !skipped.default_prevented);
        assert!(seen.borrow().is_empty());
        assert!(
            router
                .mouse_button(path, &event())
                .unwrap()
                .default_prevented
        );
        assert_eq!(seen.take(), [svg, path, path, svg]);
        assert!(
            !router
                .mouse_button(svg, &event())
                .unwrap()
                .default_prevented
        );
        assert_eq!(seen.take(), [svg, svg]);
        router.dispatch(button, &event()).unwrap();
        assert_eq!(seen.take(), [doc, outer, button, button, outer, doc]);
        router.set_disabled_control(button, false).unwrap();
        router.mouse_button(path, &event()).unwrap();
        assert_eq!(
            seen.take(),
            [doc, outer, button, svg, path, path, svg, button, outer, doc]
        );
        assert_eq!(
            router.mouse_button(button, &click()),
            Err(Error::WrongInterface)
        );
    }
}

#[test]
fn captured_mouse_release_uses_the_current_disabled_boundary() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let button = router.mount(Some(root)).unwrap();
    let child = router.mount(Some(button)).unwrap();
    let other = router.mount(Some(root)).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    for kind in [Kind::Pointerup, Kind::Mouseup] {
        let seen = seen.clone();
        router
            .listen(root, kind, Options::default(), move |_, ctx| {
                seen.borrow_mut().push((kind, ctx.target()));
            })
            .unwrap();
    }
    for (hit, capture) in [(child, other), (other, child), (other, button)] {
        let mut p = Pointer {
            pointer_type: "mouse",
            pointer_id: 1,
            buttons: 1,
            ..Default::default()
        };
        router.set_disabled_control(button, false).unwrap();
        router.pointer_edge(button, Kind::Pointerdown, p).unwrap();
        router.set_pointer_capture(capture, 1).unwrap();
        router.set_disabled_control(button, true).unwrap();
        let dest = router.pending_capture(1).unwrap_or(hit);
        p.buttons = 0;
        router.pointer_edge(hit, Kind::Pointerup, p).unwrap();
        let up = Event::new(Kind::Mouseup, Data::Mouse(p), true, true).unwrap();
        assert!(!router.mouse_button(dest, &up).unwrap().default_prevented);
        assert!(router.pending_capture(1).is_none());
        let mut expected = vec![(Kind::Pointerup, capture)];
        if capture == other {
            expected.push((Kind::Mouseup, other));
        }
        assert_eq!(seen.take(), expected);
    }
}

#[test]
fn disabled_button_truncates_user_clicks_but_not_synthetic_dispatch() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let button = router.mount(Some(root)).unwrap();
    let span = router.mount(Some(button)).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    for at in [root, button, span] {
        for capture in [true, false] {
            let log = seen.clone();
            router
                .listen(
                    at,
                    Kind::Click,
                    Options {
                        capture,
                        ..Default::default()
                    },
                    move |_, _| log.borrow_mut().push(at),
                )
                .unwrap();
        }
    }
    router.set_disabled_control(button, true).unwrap();
    assert!(router.click(button, &click()).unwrap().default_prevented);
    router.click(span, &click()).unwrap();
    assert_eq!(*seen.borrow(), [span, span]);
    seen.borrow_mut().clear();
    router.click_current(button).unwrap();
    assert!(seen.borrow().is_empty());
    router.click_current(span).unwrap();
    assert_eq!(*seen.borrow(), [root, button, span, span, button, root]);
    seen.borrow_mut().clear();
    router.dispatch(span, &click()).unwrap();
    assert_eq!(*seen.borrow(), [root, button, span, span, button, root]);
    router.set_disabled_control(button, false).unwrap();
    seen.borrow_mut().clear();
    router.click(span, &click()).unwrap();
    assert_eq!(seen.borrow().len(), 6);
}

#[test]
fn projected_path_tracks_identity_edits_and_isolates_nested_dispatch() {
    use ruvue_runtime::Value;
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let child = router.mount(Some(root)).unwrap();
    router.set_id(root, Some("root")).unwrap();
    router.set_id(child, Some("child")).unwrap();
    router.set_instance(child, 7).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    for (at, capture) in [(root, true), (child, false), (root, false)] {
        let seen = seen.clone();
        router
            .listen(
                at,
                Kind::Click,
                Options {
                    capture,
                    ..Default::default()
                },
                move |router, ctx| {
                    let read = || {
                        let mut projected = Vec::new();
                        router.project_script_listener(ctx, &mut projected, true);
                        let Some(Value::String(path)) = projected.pop() else {
                            panic!()
                        };
                        seen.borrow_mut().push(path);
                    };
                    read();
                    if capture && ctx.target() == child {
                        router.dispatch(root, &click()).unwrap();
                        read();
                        router.set_id(child, Some("new")).unwrap();
                        read();
                        router.set_instance(child, 9).unwrap();
                    } else if at == child {
                        router.unmount(child);
                    }
                },
            )
            .unwrap();
    }
    router.dispatch(child, &click()).unwrap();
    assert_eq!(
        *seen.borrow(),
        [
            r#"[1,["child","root"],["7",null]]"#,
            r#"[0,["root"],[null]]"#,
            r#"[0,["root"],[null]]"#,
            r#"[1,["child","root"],["7",null]]"#,
            r#"[1,["new","root"],["7",null]]"#,
            r#"[0,["new","root"],["9",null]]"#,
            r#"[1,["","root"],[null,null]]"#,
        ]
    );
}

#[test]
fn detached_script_path_keeps_its_boundary_and_refreshes_both_columns() {
    use ruvue_runtime::Value;
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let parent = router.mount(Some(root)).unwrap();
    let leaf = router.mount(Some(parent)).unwrap();
    router.detach_branch(parent, &Default::default());
    router.set_instance(leaf, u64::MAX).unwrap();
    router.set_id(leaf, Some("a\"b")).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    for (at, capture) in [
        (parent, true),
        (leaf, false),
        (parent, false),
        (root, false),
    ] {
        let seen = seen.clone();
        router
            .listen(
                at,
                Kind::Click,
                Options {
                    capture,
                    ..Default::default()
                },
                move |router, ctx| {
                    let mut fields = Vec::new();
                    router.project_script_listener(ctx, &mut fields, true);
                    let Some(Value::String(path)) = fields.pop() else {
                        panic!()
                    };
                    seen.borrow_mut().push(path);
                    if capture {
                        router.set_id(parent, Some("active")).unwrap();
                        router.set_instance(parent, 12).unwrap();
                    }
                },
            )
            .unwrap();
    }
    router.dispatch(leaf, &click()).unwrap();
    assert_eq!(
        *seen.borrow(),
        [
            r#"[1,["a\"b",""],["18446744073709551615",null],false]"#,
            r#"[0,["a\"b","active"],["18446744073709551615","12"],false]"#,
            r#"[1,["a\"b","active"],["18446744073709551615","12"],false]"#,
        ]
    );
}

#[test]
fn nested_dispatch_preserves_short_and_deep_paths() {
    for depth in [1, 31, 32, 33, 96] {
        let router = Router::default();
        let other = router.mount(None).unwrap();
        let mut nodes = Vec::new();
        for _ in 0..depth {
            nodes.push(router.mount(nodes.last().copied()).unwrap());
        }
        nodes.reverse();
        let target = nodes[0];
        let seen = Rc::new(Cell::new(false));
        let called = seen.clone();
        router
            .listen(
                *nodes.last().unwrap(),
                Kind::Click,
                Options::default(),
                move |r, ctx| {
                    assert_eq!(ctx.composed_path(), nodes);
                    r.dispatch(other, &click()).unwrap();
                    assert_eq!(ctx.composed_path(), nodes);
                    called.set(true);
                },
            )
            .unwrap();
        router.dispatch(target, &click()).unwrap();
        assert!(seen.get());
    }
}

#[test]
fn current_click_is_untrusted_nested_and_guarded_per_target() {
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let one = router.mount(Some(parent)).unwrap();
    let two = router.mount(Some(parent)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for at in [one, two, parent] {
        let seen = log.clone();
        router
            .listen(at, Kind::Click, Options::default(), move |r, c| {
                assert!(c.event.bubbles() && c.event.cancelable() && c.event.composed());
                assert!(!c.event.is_trusted());
                let Data::Pointer(p) = c.event.data() else {
                    panic!()
                };
                assert_eq!(
                    (
                        p.pointer_id,
                        p.detail,
                        p.pointer_type,
                        p.buttons,
                        p.width,
                        p.height
                    ),
                    (-1, 0, "", 0, 1., 1.)
                );
                seen.borrow_mut().push((at, c.target()));
                if at == one {
                    r.click_current(one).unwrap();
                    r.click_current(two).unwrap();
                }
                if at == two {
                    r.click_current(one).unwrap();
                }
            })
            .unwrap();
    }
    router.click_current(one).unwrap();
    assert_eq!(
        *log.borrow(),
        [(one, one), (two, two), (parent, two), (parent, one)]
    );
    log.borrow_mut().clear();
    router.set_disabled_control(one, true).unwrap();
    router.click_current(one).unwrap();
    assert!(log.borrow().is_empty());
    router.set_disabled_control(one, false).unwrap();
    router.click_current(one).unwrap();
    assert_eq!(log.borrow().len(), 4);
    router.unmount(one);
    assert_eq!(router.click_current(one), Err(Error::Unmounted));
}

#[test]
fn activation_guard_skips_disabled_preparation() {
    let router = Router::default();
    let button = router.mount(None).unwrap();
    router.set_disabled_control(button, true).unwrap();
    let outcome = router
        .activate(
            button,
            &click(),
            || -> fn() { panic!("prepared disabled control") },
            || panic!("committed disabled control"),
        )
        .unwrap();
    assert!(outcome.default_prevented && outcome.target_alive);
}

#[test]
fn activation_guard_rolls_back_on_unwind_and_can_run_again() {
    let router = Router::default();
    let button = router.mount(None).unwrap();
    let original = CheckboxState {
        checked: false,
        indeterminate: true,
    };
    router.set_checkbox(button, original).unwrap();
    router
        .listen(
            button,
            Kind::Click,
            Options {
                once: true,
                ..Default::default()
            },
            |_, _| panic!("listener interrupted activation"),
        )
        .unwrap();
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        router.click_current(button)
    }));
    assert!(interrupted.is_err());
    assert_eq!(router.checkbox(button), Some(original));
    router.click_current(button).unwrap();
    assert_eq!(
        router.checkbox(button),
        Some(CheckboxState {
            checked: true,
            indeterminate: false
        })
    );
}

#[test]
fn activation_guard_observes_listeners_added_during_click_and_input() {
    let router = Router::default();
    let parent = router.mount(None).unwrap();
    let element = router.mount(Some(parent)).unwrap();
    router
        .set_checkbox(
            element,
            CheckboxState {
                checked: false,
                indeterminate: false,
            },
        )
        .unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let once = Options {
        once: true,
        ..Default::default()
    };
    router
        .listen(element, Kind::Click, once, move |router, ctx| {
            log.borrow_mut().push(ctx.event.kind());
            let log = log.clone();
            router
                .listen(parent, Kind::Input, once, move |router, ctx| {
                    log.borrow_mut().push(ctx.event.kind());
                    let log = log.clone();
                    router
                        .listen(element, Kind::Change, once, move |_, ctx| {
                            log.borrow_mut().push(ctx.event.kind())
                        })
                        .unwrap();
                })
                .unwrap();
        })
        .unwrap();
    router.click_current(element).unwrap();
    router.click_current(element).unwrap();
    assert_eq!(*seen.borrow(), [Kind::Click, Kind::Input, Kind::Change]);
    assert!(!router.checkbox(element).unwrap().checked);
}

#[test]
fn pointer_common_target_follows_live_parent_edges() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    let other = router.mount(None).unwrap();
    let branch = router.mount(Some(root)).unwrap();
    let sibling = router.mount(Some(branch)).unwrap();
    let mut deep = branch;
    for _ in 0..64 {
        deep = router.mount(Some(deep)).unwrap();
    }
    for (a, b, expected) in [
        (deep, deep, Some(deep)),
        (branch, deep, Some(branch)),
        (deep, sibling, Some(branch)),
        (deep, root, Some(root)),
        (deep, other, None),
    ] {
        assert_eq!(router.common_target(a, b), expected);
        assert_eq!(router.common_target(b, a), expected);
    }
    router.detach_branch(branch, &Default::default());
    assert_eq!(router.common_target(root, deep), None);
    assert_eq!(router.common_target(deep, sibling), Some(branch));
    assert!(router.unmount(branch));
    assert_eq!(router.common_target(deep, deep), None);
    assert_eq!(router.common_target(root, deep), None);
}

#[test]
fn synthetic_click_dispatch_activates_choices_before_capture_and_commits_before_return() {
    for disabled in [false, true] {
        let r = Router::default();
        let parent = r.mount(None).unwrap();
        let at = r.mount(Some(parent)).unwrap();
        let old = CheckboxState {
            checked: false,
            indeterminate: true,
        };
        let new = CheckboxState {
            checked: true,
            indeterminate: false,
        };
        r.set_checkbox(at, old).unwrap();
        r.set_disabled_control(at, disabled).unwrap();
        let log = Rc::new(RefCell::new(Vec::new()));
        for kind in [Kind::Click, Kind::Input, Kind::Change] {
            let log = log.clone();
            r.listen(
                parent,
                kind,
                Options {
                    capture: true,
                    ..Default::default()
                },
                move |tree, c| {
                    log.borrow_mut()
                        .push((kind, tree.checkbox(c.target()).unwrap()));
                },
            )
            .unwrap();
        }
        let plain = Event::custom(
            "click",
            (),
            EventInit {
                bubbles: true,
                cancelable: true,
                composed: false,
            },
        );
        assert!(r.dispatch_event(at, &plain).unwrap());
        assert_eq!(*log.borrow(), [(Kind::Click, old)]);
        log.borrow_mut().clear();
        r.listen(
            at,
            Kind::Click,
            Options {
                once: true,
                ..Default::default()
            },
            |_, c| c.prevent_default(),
        )
        .unwrap();
        assert!(!r.dispatch_event(at, &click()).unwrap());
        assert_eq!(*log.borrow(), [(Kind::Click, new)]);
        assert_eq!(r.checkbox(at), Some(old));
        log.borrow_mut().clear();
        assert!(r.dispatch_event(at, &click()).unwrap());
        assert_eq!(
            *log.borrow(),
            [(Kind::Click, new), (Kind::Input, new), (Kind::Change, new)]
        );
        assert_eq!(r.checkbox(at), Some(new));
        if disabled {
            log.borrow_mut().clear();
            r.click(at, &click()).unwrap();
            assert!(log.borrow().is_empty());
            assert_eq!(r.checkbox(at), Some(new));
        }
    }
}

#[test]
fn synthetic_click_dispatch_restores_radio_group_and_skips_repeat_change() {
    let r = Router::default();
    let a = r.mount(None).unwrap();
    let b = r.mount(None).unwrap();
    r.set_radio(a, "group".into(), true).unwrap();
    r.set_radio(b, "group".into(), false).unwrap();
    let changes = Rc::new(Cell::new(0));
    let n = changes.clone();
    r.listen(b, Kind::Change, Options::default(), move |_, _| {
        n.set(n.get() + 1)
    })
    .unwrap();
    r.listen(
        b,
        Kind::Click,
        Options {
            once: true,
            ..Default::default()
        },
        move |tree, c| {
            assert_eq!(tree.radio_checked(a), Some(false));
            assert_eq!(tree.radio_checked(b), Some(true));
            c.prevent_default();
        },
    )
    .unwrap();
    assert!(!r.dispatch_event(b, &click()).unwrap());
    assert_eq!(r.radio_checked(a), Some(true));
    assert_eq!(r.radio_checked(b), Some(false));
    assert_eq!(changes.get(), 0);
    for _ in 0..2 {
        assert!(r.dispatch_event(b, &click()).unwrap());
        assert_eq!(changes.get(), 1);
        assert_eq!(r.radio_checked(b), Some(true));
    }
}

#[test]
fn named_mouse_and_pointer_events_use_supplied_flags_and_real_activation() {
    for make in [
        Event::mouse_event as fn(&'static str, Pointer, EventInit) -> Event,
        Event::pointer_event,
    ] {
        let r = Router::default();
        let parent = r.mount(None).unwrap();
        let child = r.mount(Some(parent)).unwrap();
        r.set_checkbox(
            child,
            CheckboxState {
                checked: false,
                indeterminate: true,
            },
        )
        .unwrap();
        r.listen(parent, Kind::Click, Options::default(), |_, _| {
            panic!("unexpected bubbling")
        })
        .unwrap();
        r.listen(child, Kind::Click, Options::default(), |_, c| {
            c.prevent_default()
        })
        .unwrap();
        let event = make("click", Pointer::default(), EventInit::default());
        assert!(!event.composed() && !event.is_trusted());
        assert!(event.detail::<()>().is_none());
        assert!(r.dispatch_event(child, &event).unwrap());
        assert_eq!(
            r.checkbox(child).unwrap(),
            CheckboxState {
                checked: true,
                indeterminate: false
            }
        );
        let second = make(
            "click",
            Pointer::default(),
            EventInit {
                cancelable: true,
                composed: true,
                ..Default::default()
            },
        );
        assert!(second.composed());
        assert!(!r.dispatch_event(child, &second).unwrap());
        assert_eq!(
            r.checkbox(child).unwrap(),
            CheckboxState {
                checked: true,
                indeterminate: false
            }
        );
        let case = make("Click", Pointer::default(), EventInit::default());
        assert_eq!(case.event_type(), "Click");
        assert!(r.dispatch_event(child, &case).unwrap());
        assert!(r.checkbox(child).unwrap().checked);
    }
}

#[test]
fn direct_environment_dispatch_visits_each_target_once() {
    let router = Router::default();
    let doc = router.environment_target(false);
    let win = router.environment_target(true);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let click = || {
        Event::custom(
            "click",
            (),
            EventInit {
                bubbles: true,
                cancelable: true,
                composed: false,
            },
        )
    };
    let log = seen.clone();
    router
        .listen(doc, Kind::Click, Options::default(), move |r, c| {
            assert_eq!(c.composed_path(), [doc, win]);
            log.borrow_mut().push(c.phase);
            assert!(r.dispatch_event(win, &click()).unwrap());
            c.prevent_default();
        })
        .unwrap();
    assert!(!router.listens_on_path(win, &[Kind::Click]));
    for capture in [true, false] {
        let log = seen.clone();
        router
            .listen(
                win,
                Kind::Click,
                Options {
                    capture,
                    ..Default::default()
                },
                move |_, c| {
                    if c.phase == Phase::Target {
                        assert_eq!(c.composed_path(), [win]);
                    }
                    log.borrow_mut().push(c.phase);
                },
            )
            .unwrap();
    }
    assert!(!router.dispatch_event(doc, &click()).unwrap());
    assert_eq!(
        *seen.borrow(),
        [
            Phase::Capture,
            Phase::Target,
            Phase::Target,
            Phase::Target,
            Phase::Bubble
        ]
    );
    router
        .listen(doc, Kind::Load, Options::default(), move |_, c| {
            assert_eq!(c.composed_path(), [doc]);
            assert_eq!(c.phase, Phase::Target);
        })
        .unwrap();
    router
        .listen(win, Kind::Load, Options::default(), |_, _| {
            panic!("load reached Window")
        })
        .unwrap();
    router
        .dispatch_event(
            doc,
            &Event::custom(
                "load",
                (),
                EventInit {
                    bubbles: true,
                    ..Default::default()
                },
            ),
        )
        .unwrap();
}

#[test]
fn global_targets_survive_element_teardown_and_cannot_be_reparented() {
    let router = Router::default();
    let root = router.mount(None).unwrap();
    for window in [false, true] {
        let target = router.environment_target(window);
        assert!(router.mount(Some(target)).is_err());
        assert!(router.reparent(root, Some(target)).is_err());
        assert!(router.reparent(target, Some(root)).is_err());
        router.detach_branch(target, &Default::default());
        assert!(!router.unmount(target));
    }
    assert!(router.unmount(root));
    let doc = router.environment_target(false);
    let win = router.environment_target(true);
    let seen = Rc::new(Cell::new(false));
    let called = seen.clone();
    router
        .listen(win, Kind::Click, Options::default(), move |_, c| {
            assert_eq!(c.phase, Phase::Bubble);
            called.set(true);
        })
        .unwrap();
    router.dispatch_event(doc, &click()).unwrap();
    assert!(seen.get());
}
