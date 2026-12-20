use crate::input::InputTree;
use ruvis::ui::{self, taffy::prelude::*};
use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};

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
            tree.router
                .listen(root, k, Options::default(), move |r, c| {
                    count.set(count.get() + 1);
                    if k != Kind::Keydown {
                        assert_eq!(c.target(), box_el);
                    }
                    match c.event.data() {
                        Data::Pointer(p) if k == Kind::Pointerdown => {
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
        let edge = |x, phase| ui::Contact {
            id: u64::MAX,
            device: ui::PointerDevice::Mouse,
            phase,
            position: [x * f64::from(scale), 10.],
            pressure: None,
            tilt: None,
        };
        assert!(scene.preview_pointer(edge(12., ui::PointerPhase::Start), 0, mods));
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
    }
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
        s.scroll_to(h, y).unwrap();
        s.render().unwrap();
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
