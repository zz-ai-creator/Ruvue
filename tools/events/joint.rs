use crate::input::InputTree;
use ruvis::ui::{self, taffy::prelude::*};
use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};

#[test]
fn observer_without_authored_listener_can_retire_during_dispatch() {
    let mut scene = ui::Scene::new(160, 100, 1.).unwrap();
    let tree = Rc::new(InputTree::default());
    tree.mount(scene.root(), None).unwrap();
    tree.install(&mut scene);
    let weak = Rc::downgrade(&tree);
    tree.observe_raw(move |_, raw, reply| {
        if let ui::RawInput::Key { event, .. } = raw
            && event.key == "Escape"
        {
            assert!(!reply.prevent_default);
            reply.prevent_default = true;
            weak.upgrade().unwrap().clear_raw_observer();
        }
    });
    let escape = ui::KeyInput {
        key: "Escape".into(),
        pressed: true,
        repeat: false,
        shift: false,
        alt: false,
        ctrl: false,
        meta: false,
    };
    assert!(scene.route_physical_key(&escape, Some("Escape")));
    assert!(!scene.route_physical_key(&escape, Some("Escape")));
}

#[test]
fn raw_edges() {
    for scale in [1., 1.25, 2.] {
        let mut scene = ui::Scene::new(400, 240, scale).unwrap();
        let h = scene
            .append(
                scene.root(),
                Style {
                    size: Size {
                        width: length(64.),
                        height: length(64.),
                    },
                    ..Default::default()
                },
                ui::Visual::Panel(ui::Ink::Rgb(0x445566), 0.),
            )
            .unwrap();
        scene.render().unwrap();
        let tree = Rc::new(InputTree::default());
        let root = tree.mount(scene.root(), None).unwrap();
        let box_el = tree.mount(h, Some(root)).unwrap();
        tree.install(&mut scene);
        let seen = Rc::new(Cell::new(0));
        for k in [
            Kind::Pointerdown,
            Kind::Pointermove,
            Kind::Pointerup,
            Kind::Gotpointercapture,
            Kind::Lostpointercapture,
            Kind::Wheel,
            Kind::Keydown,
        ] {
            let count = seen.clone();
            let input = Rc::downgrade(&tree);
            tree.router
                .listen(root, k, Options::default(), move |r, c| {
                    count.set(count.get() + 1);
                    if k != Kind::Keydown {
                        assert_eq!(c.target(), box_el);
                    }
                    match c.event.data() {
                        Data::Pointer(p) if k == Kind::Pointerdown => {
                            assert_eq!(
                                input.upgrade().unwrap().client_rect(box_el),
                                Some([0., 0., 64., 64.])
                            );
                            assert_eq!(p.client_x, 12.);
                            assert!(p.modifiers.shift_key);
                            r.set_pointer_capture(box_el, p.pointer_id).unwrap();
                            c.prevent_default();
                        }
                        Data::Pointer(p) if k == Kind::Pointermove => assert_eq!(p.client_x, 120.),
                        Data::Wheel { delta, .. } => {
                            assert_eq!(*delta, [0., 8., 0.]);
                            c.prevent_default()
                        }
                        Data::Keyboard(key) => {
                            if key.key == "Escape" {
                                return;
                            }
                            assert_eq!(key.code, "KeyA");
                            c.prevent_default()
                        }
                        _ => {}
                    }
                })
                .unwrap();
        }
        let mods = ui::ActivationModifiers {
            shift: true,
            ..Default::default()
        };
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        tree.observe_raw(move |_, raw, reply| {
            if let ui::RawInput::Pointer { contact, hit, .. } = raw {
                count.set(count.get() + 1);
                if matches!(contact.phase, ui::PointerPhase::Start) {
                    assert_eq!(*hit, Some(h));
                    assert!(reply.prevent_default);
                    assert_eq!(reply.capture, Some(Some(h)));
                    reply.prevent_default = false;
                    reply.capture = Some(None);
                }
            }
        });
        let edge = |x, phase| ui::Contact {
            id: u64::MAX,
            device: ui::PointerDevice::Mouse,
            phase,
            position: [x * f64::from(scale), 10.],
            pressure: None,
            tilt: None,
        };
        assert!(scene.preview_pointer(edge(12., ui::PointerPhase::Start), 0, mods));
        assert_eq!(tree.client_rect(box_el), None);
        assert_eq!(scene.pointer_capture(u64::MAX), Some(h));
        assert!(!scene.preview_pointer(edge(120., ui::PointerPhase::Move), -1, mods));
        assert!(!scene.preview_pointer(edge(120., ui::PointerPhase::End), 0, mods));
        assert_eq!(scene.pointer_capture(u64::MAX), None);
        assert!(scene.preview_wheel([10., 10.], [0., 8. * f64::from(scale)], false, mods));
        assert!(scene.route_physical_key(
            &ui::KeyInput {
                key: "a".into(),
                pressed: true,
                repeat: false,
                shift: false,
                ctrl: false,
                alt: false,
                meta: false
            },
            Some("KeyA")
        ));
        assert_eq!(seen.get(), 7);
        assert_eq!(calls.get(), 3);
        tree.observe_raw(|_, raw, reply| {
            if matches!(raw,ui::RawInput::Key{event,..} if event.key=="Escape") {
                assert!(!reply.prevent_default);
                reply.prevent_default = true;
            }
        });
        let escape = ui::KeyInput {
            key: "Escape".into(),
            pressed: true,
            repeat: false,
            shift: false,
            alt: false,
            ctrl: false,
            meta: false,
        };
        assert!(scene.route_physical_key(&escape, Some("Escape")));
        tree.clear_raw_observer();
        assert!(!scene.route_physical_key(&escape, Some("Escape")));
    }
}
#[test]
fn auxiliary_release_targets_common_ancestor() {
    let mut s = ui::Scene::new(400, 240, 1.25).unwrap();
    let t = Rc::new(InputTree::default());
    let root = t.mount(s.root(), None).unwrap();
    let mut rows = vec![];
    for _ in 0..2 {
        let h = s
            .append(
                s.root(),
                Style {
                    size: Size {
                        width: length(64.),
                        height: length(64.),
                    },
                    ..Default::default()
                },
                ui::Visual::Panel(ui::Ink::Rgb(0x445566), 0.),
            )
            .unwrap();
        rows.push(t.mount(h, Some(root)).unwrap());
    }
    s.render().unwrap();
    t.install(&mut s);
    let seen = Rc::new(Cell::new(None));
    let log = seen.clone();
    t.router
        .listen(root, Kind::Auxclick, Options::default(), move |_, c| {
            let Data::Pointer(p) = c.event.data() else {
                panic!()
            };
            log.set(Some((c.target(), p.client_x, p.button)));
            c.prevent_default();
        })
        .unwrap();
    use ui::PointerPhase::{Cancel, End, Start};
    let mut send = |phase, x, button| {
        s.preview_pointer(
            ui::Contact {
                id: u64::MAX,
                device: ui::PointerDevice::Mouse,
                phase,
                position: [x, 10.],
                pressure: None,
                tilt: None,
            },
            button,
            Default::default(),
        )
    };
    assert!(!send(Start, 10., 1));
    assert!(send(End, 11., 1));
    assert_eq!(seen.take(), Some((rows[0], 8., 1)));
    assert!(!send(Start, 10., 2));
    assert!(send(End, 101., 2));
    assert_eq!(seen.take(), Some((root, 80., 2)));
    send(Start, 10., 1);
    send(Cancel, 10., -1);
    assert!(!send(End, 11., 1));
    assert_eq!(seen.take(), None);
}
#[test]
fn scroll_and_focus() {
    use std::time::{Duration, Instant};
    let mut s = ui::Scene::new(160, 100, 1.).unwrap();
    let now = Instant::now();
    s.set_clock_time(Some(now));
    let h = s
        .append(
            s.root(),
            Style {
                size: Size {
                    width: length(160.),
                    height: length(100.),
                },
                ..Default::default()
            },
            ui::Visual::Empty,
        )
        .unwrap();
    s.virtual_list(h, 10000, 20., |_| {
        ui::Visual::Panel(ui::Ink::Rgb(0x336699), 0.)
    })
    .unwrap();
    s.render().unwrap();
    let t = Rc::new(InputTree::default());
    let root = t.mount(s.root(), None).unwrap();
    let el = t.mount(h, Some(root)).unwrap();
    let log = Rc::new(std::cell::RefCell::new(Vec::new()));
    for kind in [
        Kind::Scroll,
        Kind::Scrollend,
        Kind::Focus,
        Kind::Focusin,
        Kind::Blur,
        Kind::Focusout,
    ] {
        let l = log.clone();
        t.router
            .listen(
                root,
                kind,
                Options {
                    capture: true,
                    ..Default::default()
                },
                move |_, c| l.borrow_mut().push((kind, c.target())),
            )
            .unwrap();
    }
    let ids = t.observe_scroll(&mut s, h).unwrap();
    for (ms, y) in [(0, 100.), (90, 150.)] {
        s.tick(now + Duration::from_millis(ms));
        let before = log.borrow().len();
        assert!(s.scroll_to(h, y).unwrap());
        s.render().unwrap();
        assert_eq!(log.borrow().len(), before + 1);
        assert!(!s.scroll_to(h, y).unwrap());
        s.render().unwrap();
        assert_eq!(log.borrow().len(), before + 1);
        assert_eq!(t.router.scroll_offset(el), Some([0., y]));
        assert_eq!(t.router.scroll_offset(root), Some([0., 0.]));
    }
    s.tick(now + Duration::from_millis(209));
    assert_eq!(log.borrow().len(), 2);
    s.tick(now + Duration::from_millis(210));
    assert_eq!(
        *log.borrow(),
        [
            (Kind::Scroll, el),
            (Kind::Scroll, el),
            (Kind::Scrollend, el)
        ]
    );
    for id in ids {
        assert!(s.unlisten(id));
    }
    let field = s
        .append(
            s.root(),
            Style {
                position: Position::Absolute,
                size: Size {
                    width: length(80.),
                    height: length(30.),
                },
                ..Default::default()
            },
            ui::Visual::Empty,
        )
        .unwrap();
    s.text_field(field, "Title", "").unwrap();
    let e = t.mount(field, Some(root)).unwrap();
    s.render().unwrap();
    s.focus_preserving_modality(field).unwrap();
    t.sync_focus(&s);
    t.sync_focus(&s);
    s.dispatch(ui::Input::Blur);
    t.sync_focus(&s);
    assert_eq!(
        log.borrow()[3..],
        [
            (Kind::Focus, e),
            (Kind::Focusin, e),
            (Kind::Blur, e),
            (Kind::Focusout, e)
        ]
    );
}

#[test]
fn edit_edges() {
    use ui::Edit::*;
    let mut s = ui::Scene::new(160, 100, 1.).unwrap();
    let field = s
        .append(
            s.root(),
            Style {
                size: Size {
                    width: length(140.),
                    height: length(36.),
                },
                ..Default::default()
            },
            ui::Visual::Empty,
        )
        .unwrap();
    s.text_field(field, "Name", "").unwrap();
    let t = Rc::new(InputTree::default());
    let el = t.mount(field, None).unwrap();
    t.install_editor(&mut s);
    s.render().unwrap();
    s.focus_preserving_modality(field).unwrap();
    t.watch_change(el);
    t.sync_focus(&s);
    let changes = Rc::new(std::cell::RefCell::new(Vec::new()));
    let values = changes.clone();
    t.router
        .listen(el, Kind::Change, Options::default(), move |_, c| {
            let Data::TextCommit(value) = c.event.data() else {
                panic!()
            };
            values.borrow_mut().push(value.clone());
        })
        .unwrap();
    let log = Rc::new(std::cell::RefCell::new(Vec::new()));
    use Kind::{
        Beforeinput, Compositionend, Compositionstart, Compositionupdate, Input, Selectionchange,
    };
    for k in [
        Compositionstart,
        Compositionupdate,
        Compositionend,
        Beforeinput,
        Input,
        Selectionchange,
    ] {
        let l = log.clone();
        t.router
            .listen(el, k, Options::default(), move |_, c| {
                l.borrow_mut().push(k);
                if let Data::Input {
                    data: Some(text),
                    target_value,
                    ..
                } = c.event.data()
                {
                    if text == "中" {
                        assert_eq!(
                            target_value.as_deref(),
                            Some(if k == Beforeinput { "" } else { "中" })
                        );
                    } else if text == "😀" {
                        assert_eq!(
                            target_value.as_deref(),
                            Some(if k == Beforeinput { "中" } else { "中😀" })
                        );
                    }
                    if text == "x" {
                        c.prevent_default()
                    }
                    assert_ne!(text, "private");
                }
            })
            .unwrap();
    }
    s.edit(Type("x".into()));
    assert_eq!(s.editor(field).unwrap().text(), "");
    assert_eq!(*log.borrow(), [Beforeinput]);
    log.borrow_mut().clear();
    let finished = Rc::new(std::cell::RefCell::new(Vec::new()));
    let endings = finished.clone();
    t.router
        .listen(el, Compositionend, Options::default(), move |_, c| {
            let Data::Composition(text) = c.event.data() else {
                panic!()
            };
            endings.borrow_mut().push(text.clone());
        })
        .unwrap();
    s.edit(Preedit("ni".into(), None));
    s.edit(Cancel);
    assert_eq!(s.editor(field).unwrap().text(), "");
    assert_eq!(
        *log.borrow(),
        [Compositionstart, Compositionupdate, Compositionend]
    );
    assert_eq!(*finished.borrow(), [""]);
    log.borrow_mut().clear();
    s.edit(Preedit("zh".into(), None));
    s.edit(Preedit("中".into(), None));
    s.edit(Commit("中".into()));
    assert_eq!(
        *log.borrow(),
        [
            Compositionstart,
            Compositionupdate,
            Compositionupdate,
            Beforeinput,
            Input,
            Compositionend,
            Selectionchange
        ]
    );
    assert_eq!(*finished.borrow(), ["", "中"]);
    s.edit(Type("😀".into()));
    assert_eq!(InputTree::selection(&s, field), Some((3, 3, false)));
    s.edit(All);
    let (start, end, _) = InputTree::selection(&s, field).unwrap();
    assert_eq!((start, end), (0, 3));
    s.set_editor_read_only(field, true).unwrap();
    log.borrow_mut().clear();
    s.edit(Paste("no".into()));
    assert!(log.borrow().is_empty());
    assert_eq!(s.editor(field).unwrap().text(), "中😀");
    s.set_editor_read_only(field, false).unwrap();
    assert!(changes.borrow().is_empty());
    s.dispatch(ui::Input::Blur);
    t.sync_focus(&s);
    assert_eq!(*changes.borrow(), ["中😀"]);
    s.focus_preserving_modality(field).unwrap();
    t.sync_focus(&s);
    s.edit(Type("rejected".into()));
    s.reconcile_editor(field, "restored").unwrap();
    s.dispatch(ui::Input::Blur);
    t.sync_focus(&s);
    assert_eq!(*changes.borrow(), ["中😀"]);
    s.focus_preserving_modality(field).unwrap();
    t.sync_focus(&s);
    s.set_password(field, true).unwrap();
    for kind in [Beforeinput, Input] {
        t.router
            .listen(el, kind, Options::default(), |_, c| {
                assert!(matches!(
                    c.event.data(),
                    Data::Input {
                        data: None,
                        target_value: None,
                        ..
                    }
                ));
            })
            .unwrap();
    }
    s.edit(Type("private".into()));
    s.edit(Preedit("密码".into(), None));
    s.edit(Commit("密码".into()));
    assert_eq!(*finished.borrow(), ["", "中", ""]);
    assert!(log.borrow().contains(&Input));
    s.dispatch(ui::Input::Blur);
    t.sync_focus(&s);
    assert_eq!(*changes.borrow(), ["中😀"]);
}

#[test]
fn template_drop() {
    use ruvue_compiler::{
        Role,
        event_binding::{Source, compile},
    };
    let c=ruvue_compiler::compile(r#"<template><div @dragover.prevent="accept($event)" @drop.prevent="receive($event.dataTransfer)" /></template>"#,std::path::Path::new(".")).unwrap();
    let mut s = ui::Scene::new(160, 100, 1.).unwrap();
    let h = s
        .append(
            s.root(),
            Style {
                size: Size {
                    width: length(120.),
                    height: length(64.),
                },
                ..Default::default()
            },
            ui::Visual::Panel(ui::Ink::Rgb(0xffffff), 0.),
        )
        .unwrap();
    s.render().unwrap();
    let t = Rc::new(InputTree::default());
    let el = t.mount(h, None).unwrap();
    t.observe_drop(&mut s, h).unwrap();
    let got = Rc::new(std::cell::RefCell::new(Vec::new()));
    let offer = ui::DragOffer::new(ui::Transfer::Text("hello".into()), None).unwrap();
    assert!(!s.drop_offer(&offer, [10, 10]));
    let mut sites = vec![];
    for a in c
        .root
        .descendants()
        .into_iter()
        .flat_map(|n| n.attributes())
        .filter(|a| a.role == Role::Event)
    {
        let action = compile(a, &[], Handler::Typed("DragEvent")).unwrap();
        let Source::Native(plan) = action.source else {
            panic!()
        };
        let mut site = Site::default();
        let out = got.clone();
        let method = action.method.to_owned();
        site.install(&t.router, el, plan, move |_, ctx| {
            let Data::Drag { transfer, .. } = ctx.event.data() else {
                panic!()
            };
            out.borrow_mut()
                .push((method.clone(), transfer.strings[0].1.clone()));
        })
        .unwrap();
        sites.push(site);
    }
    assert!(s.drag_over(&offer, [10, 10]));
    assert!(s.drop_offer(&offer, [20, 10]));
    assert_eq!(
        *got.borrow(),
        [
            ("accept".into(), String::new()),
            ("accept".into(), String::new()),
            ("receive".into(), "hello".into())
        ]
    );
    assert!(s.drag_over(&offer, [10, 10]));
    for site in &mut sites {
        site.clear(&t.router);
    }
    assert!(!s.drop_offer(&offer, [20, 10]));
    assert_eq!(got.borrow().len(), 4);
}
#[test]
fn motion_edges() {
    use std::time::{Duration, Instant};
    let mut s = ui::Scene::new(160, 100, 1.).unwrap();
    let now = Instant::now();
    s.set_clock_time(Some(now));
    let tree = InputTree::default();
    let h = s
        .append(
            s.root(),
            Style::default(),
            ui::Visual::Panel(ui::Ink::Rgb(0), 0.),
        )
        .unwrap();
    let el = tree.mount(h, None).unwrap();
    let mut q = crate::input::MotionQueue::default();
    q.install(&mut s);
    let log = Rc::new(std::cell::RefCell::new(Vec::new()));
    use Kind::{
        Animationcancel, Animationend, Animationiteration, Animationstart, Transitioncancel,
        Transitionrun, Transitionstart,
    };
    for k in [
        Animationstart,
        Animationiteration,
        Animationend,
        Animationcancel,
        Transitionrun,
        Transitionstart,
        Transitioncancel,
    ] {
        let l = log.clone();
        tree.router
            .listen(el, k, Options::default(), move |_, c| {
                match c.event.data() {
                    Data::Transition { elapsed_time, .. }
                    | Data::Animation { elapsed_time, .. } => {
                        l.borrow_mut().push((k, *elapsed_time))
                    }
                    _ => panic!(),
                }
            })
            .unwrap();
    }
    let track = ui::MotionTrack {
        property: ui::MotionProperty::Opacity,
        frames: [0., 1.]
            .map(|offset| ui::MotionKey {
                offset,
                value: ui::MotionValue::Scalar(offset as f32),
                easing: ui::Easing::Linear,
            })
            .to_vec(),
    };
    let timing = ui::MotionTiming {
        duration: Duration::from_millis(100),
        iterations: 3.,
        ..Default::default()
    };
    let id = s
        .play_motion(h, std::slice::from_ref(&track), timing)
        .unwrap();
    q.track(id, el, "fade".into(), false);
    s.tick(now + Duration::from_millis(110));
    s.tick(now + Duration::from_millis(210));
    s.tick(now + Duration::from_millis(350));
    s.cancel_motion(id, ui::MotionCancel::Restore);
    q.flush(&tree);
    assert_eq!(
        *log.borrow(),
        [
            (Animationstart, 0.),
            (Animationiteration, 0.1),
            (Animationiteration, 0.2),
            (Animationend, 0.3)
        ]
    );
    log.borrow_mut().clear();
    let id = s
        .play_motion(
            h,
            &[track],
            ui::MotionTiming {
                iterations: 1.,
                ..timing
            },
        )
        .unwrap();
    q.track(id, el, "opacity".into(), true);
    s.tick(now + Duration::from_millis(390));
    s.cancel_motion(id, ui::MotionCancel::Restore);
    q.flush(&tree);
    assert_eq!(
        *log.borrow(),
        [
            (Transitionrun, 0.),
            (Transitionstart, 0.),
            (Transitioncancel, 0.04)
        ]
    );
}

#[test]
fn utf16_selection_matches_keyboard_boundaries() {
    let mut scene = ui::Scene::new(240, 100, 1.).unwrap();
    let h = scene
        .append(
            scene.root(),
            Style {
                size: Size {
                    width: length(200.),
                    height: length(36.),
                },
                ..Default::default()
            },
            ui::Visual::Empty,
        )
        .unwrap();
    scene.text_field(h, "Unicode", "A😀中").unwrap();
    scene.render().unwrap();
    scene.focus_preserving_modality(h).unwrap();
    scene.edit(ui::Edit::Home(false));
    let tree = Rc::new(InputTree::default());
    let root = tree.mount(scene.root(), None).unwrap();
    let field = tree.mount(h, Some(root)).unwrap();
    tree.install_editor(&mut scene);
    let calls = Rc::new(std::cell::RefCell::new(Vec::new()));
    use Kind::{Select, Selectionchange};
    for kind in [Select, Selectionchange] {
        let calls = calls.clone();
        tree.router
            .listen(root, kind, Options::default(), move |_, ctx| {
                assert_eq!(ctx.target(), field);
                assert!(!ctx.event.cancelable());
                calls.borrow_mut().push(kind);
            })
            .unwrap();
    }
    use ui::Edit::{End, Home, Left, Right};
    for (command, range) in [
        (End(false), (4, 4)),
        (Left(true), (3, 4)),
        (Left(true), (1, 4)),
        (Right(false), (4, 4)),
        (Home(false), (0, 0)),
    ] {
        scene.edit(command);
        let (start, end, _) = InputTree::selection(&scene, h).unwrap();
        assert_eq!((start, end), range);
        let expected = if start == end {
            vec![Selectionchange]
        } else {
            vec![Select, Selectionchange]
        };
        assert_eq!(calls.take(), expected);
    }
    scene.edit(Home(false));
    assert!(calls.take().is_empty());
}

#[test]
fn primary_sequence_matches_browser() {
    use Kind::{Click, Dblclick, Mousedown, Mouseup, Pointerdown, Pointerup};
    use std::time::{Duration, Instant};
    for control in [true, false] {
        for prevent in [
            None,
            Some(Pointerdown),
            Some(Mousedown),
            Some(Pointerup),
            Some(Click),
        ] {
            let mut s = ui::Scene::new(200, 120, 1.).unwrap();
            let h = s
                .append(
                    s.root(),
                    Style {
                        size: Size {
                            width: length(100.),
                            height: length(48.),
                        },
                        ..Default::default()
                    },
                    ui::Visual::Panel(ui::Ink::Rgb(0x446688), 0.),
                )
                .unwrap();
            if control {
                s.control(h, "Select", ui::Role::Button).unwrap();
            }
            s.set_double_click_settings(Some(ui::DoubleClickSettings {
                interval: Duration::from_millis(450),
                radius: [4; 2],
            }));
            s.render().unwrap();
            let tree = Rc::new(InputTree::default());
            let root = tree.mount(s.root(), None).unwrap();
            let el = tree.mount(h, Some(root)).unwrap();
            tree.install(&mut s);
            let log = Rc::new(std::cell::RefCell::new(Vec::new()));
            for k in [Pointerdown, Mousedown, Pointerup, Mouseup, Click, Dblclick] {
                let log = log.clone();
                tree.router
                    .listen(el, k, Options::default(), move |_, ctx| {
                        if prevent == Some(k) {
                            ctx.prevent_default()
                        }
                        let (Data::Pointer(p) | Data::Mouse(p)) = ctx.event.data() else {
                            panic!()
                        };
                        log.borrow_mut().push((k, p.detail));
                    })
                    .unwrap();
            }
            let start = Instant::now();
            for (elapsed, x, count) in [(0, 40, 1), (450, 44, 2), (901, 44, 1), (902, 49, 1)] {
                let now = start + Duration::from_millis(elapsed);
                s.set_clock_time(Some(now));
                for down in [true, false] {
                    let cancel = s.preview_pointer(
                        ui::Contact {
                            id: u64::MAX,
                            device: ui::PointerDevice::Mouse,
                            phase: if down {
                                ui::PointerPhase::Start
                            } else {
                                ui::PointerPhase::End
                            },
                            position: [x as f64, 20.],
                            pressure: None,
                            tilt: None,
                        },
                        0,
                        Default::default(),
                    );
                    if !cancel {
                        let fired = s.dispatch_at(
                            if down {
                                ui::Input::Down(x, 20)
                            } else {
                                ui::Input::Up(x, 20)
                            },
                            now,
                        );
                        if prevent == Some(Click) {
                            assert!(fired.is_none())
                        }
                    } else if !down {
                        s.cancel_pointer_action();
                    }
                }
                let mut expected = vec![
                    (Pointerdown, 0),
                    (Mousedown, count),
                    (Pointerup, 0),
                    (Mouseup, count),
                    (Click, count),
                ];
                if prevent == Some(Pointerdown) {
                    expected.retain(|(k, _)| !matches!(k, Mousedown | Mouseup))
                }
                if count == 2 {
                    expected.push((Dblclick, 2));
                }
                assert_eq!(
                    log.take(),
                    expected,
                    "control={control}, prevent={prevent:?}"
                );
            }
        }
    }
}
