use crate::input::InputTree;
use Kind::{Beforeinput, Input, Select, Selectionchange};
use ruvis::ui::{self, taffy::prelude::*};
use ruvue_runtime::events::*;
use std::{cell::RefCell, rc::Rc};

fn node(scene: &mut ui::Scene, visual: ui::Visual) -> ui::Handle {
    scene
        .append(
            scene.root(),
            Style {
                size: Size {
                    width: length(200.),
                    height: length(32.),
                },
                ..Default::default()
            },
            visual,
        )
        .unwrap()
}

#[test]
fn ordered_editor_selection() {
    let mut s = ui::Scene::new(320, 120, 1.).unwrap();
    let h = node(&mut s, ui::Visual::Empty);
    s.text_field(h, "Name", "A😀中").unwrap();
    s.render().unwrap();
    s.focus_preserving_modality(h).unwrap();
    s.set_editor_selection(h, 8, 8).unwrap();
    let tree = Rc::new(InputTree::default());
    let field = tree.mount(h, None).unwrap();
    tree.install(&mut s);
    tree.install_editor(&mut s);
    tree.observe_selection(&mut s, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    for k in [Beforeinput, Input, Select, Selectionchange] {
        let calls = log.clone();
        tree.router
            .listen(field, k, Options::default(), move |_, _| {
                calls.borrow_mut().push(k)
            })
            .unwrap();
    }
    tree.flush_selection();
    assert!(log.borrow().is_empty());
    s.set_editor_selection(h, 8, 5).unwrap();
    s.set_editor_selection(h, 8, 1).unwrap();
    assert_eq!(InputTree::selection(&s, h), Some((1, 4, true)));
    assert!(s.set_editor_selection(h, 8, 3).is_err());
    tree.flush_selection();
    assert_eq!(log.take(), [Select, Selectionchange]);
    s.edit(ui::Edit::Type("x".into()));
    assert_eq!(log.borrow().as_slice(), [Beforeinput, Input]);
    tree.flush_selection();
    assert_eq!(log.take(), [Beforeinput, Input, Selectionchange]);
    s.set_editor_selection(h, 0, 0).unwrap();
    s.set_editor_selection(h, 2, 2).unwrap();
    tree.flush_selection();
    assert_eq!(log.take(), [Selectionchange]);
    let mouse = |s: &mut ui::Scene, phase| {
        assert!(!s.preview_pointer(
            ui::Contact {
                id: u64::MAX,
                device: ui::PointerDevice::Mouse,
                phase,
                position: [8., 10.],
                pressure: None,
                tilt: None,
            },
            0,
            ui::ActivationModifiers::default()
        ));
    };
    for end in [ui::PointerPhase::End, ui::PointerPhase::Cancel] {
        mouse(&mut s, ui::PointerPhase::Start);
        s.set_editor_selection(h, 0, 2).unwrap();
        tree.flush_selection();
        assert_eq!(log.take(), [Selectionchange]);
        mouse(&mut s, end);
        tree.flush_selection();
        if matches!(end, ui::PointerPhase::End) {
            assert_eq!(log.take(), [Select]);
        } else {
            assert!(log.take().is_empty());
        }
        s.set_editor_selection(h, 2, 2).unwrap();
        tree.flush_selection();
        assert_eq!(log.take(), [Selectionchange]);
    }
    let original = s.editor(h).unwrap().selection_offsets();
    s.edit(ui::Edit::Preedit("zh".into(), None));
    assert_eq!(log.take(), [Beforeinput, Input]);
    s.edit(ui::Edit::Cancel);
    assert_eq!(log.take(), [Beforeinput, Input]);
    assert_eq!(s.editor(h).unwrap().selection_offsets(), original);
    tree.flush_selection();
    assert!(log.borrow().is_empty());
    s.set_editor_selection(h, 0, 2).unwrap();
    tree.observe_selection(&mut s, false);
    tree.flush_selection();
    assert!(log.take().is_empty());
    tree.observe_selection(&mut s, true);
    s.set_editor_selection(h, 2, 0).unwrap();
    tree.remove(h);
    let next = tree.mount(h, None).unwrap();
    tree.seed_selection(&s, h, next);
    let calls = log.clone();
    tree.router
        .listen(next, Selectionchange, Options::default(), move |_, _| {
            calls.borrow_mut().push(Selectionchange)
        })
        .unwrap();
    tree.flush_selection();
    assert!(log.borrow().is_empty());
    s.set_editor_selection(h, 0, 0).unwrap();
    s.remove(h).unwrap();
    tree.flush_selection();
    assert!(log.borrow().is_empty());
}

#[test]
fn plain_document_selection_is_not_an_editor_event() {
    let mut s = ui::Scene::new(400, 200, 1.).unwrap();
    let label = |t: &str| ui::Visual::Text(t.into(), 16., 400, ui::Ink::Rgb(0));
    let a = node(&mut s, label("abc"));
    let b = node(&mut s, label("中文"));
    s.set_selectable(a, true).unwrap();
    s.set_selectable(b, true).unwrap();
    s.render().unwrap();
    let tree = Rc::new(InputTree::default());
    let root = tree.mount(s.root(), None).unwrap();
    tree.mount(a, Some(root)).unwrap();
    tree.mount(b, Some(root)).unwrap();
    tree.observe_selection(&mut s, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    for kind in [Select, Selectionchange] {
        let calls = log.clone();
        tree.router
            .listen(root, kind, Options::default(), move |_, ctx| {
                assert_eq!(ctx.target(), root);
                assert!(!ctx.event.bubbles());
                calls.borrow_mut().push(kind)
            })
            .unwrap();
    }
    s.select_text((b, 3), (a, 1)).unwrap();
    tree.flush_selection();
    assert_eq!(log.take(), [Selectionchange]);
    s.select_text((a, 1), (b, 3)).unwrap();
    tree.flush_selection();
    assert_eq!(log.take(), [Selectionchange]);
    s.clear_text_selection();
    s.clear_text_selection();
    tree.flush_selection();
    assert_eq!(log.take(), [Selectionchange]);
}

#[test]
fn selectstart_precedes_plain_text_selection_and_can_veto_it() {
    use ui::{Input, PointerPhase::*};
    let mut s = ui::Scene::new(400, 200, 1.).unwrap();
    let a = node(
        &mut s,
        ui::Visual::Text("abcdef".into(), 16., 400, ui::Ink::Rgb(0)),
    );
    s.set_selectable(a, true).unwrap();
    s.render().unwrap();
    let tree = Rc::new(InputTree::default());
    let root = tree.mount(s.root(), None).unwrap();
    let leaf = tree.mount(a, Some(root)).unwrap();
    tree.install(&mut s);
    tree.observe_selection(&mut s, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    for (target, kind) in [
        (leaf, Kind::Mousedown),
        (leaf, Kind::Selectstart),
        (root, Kind::Selectstart),
        (root, Selectionchange),
    ] {
        let seen = log.clone();
        tree.router
            .listen(target, kind, Options::default(), move |_, ctx| {
                if kind == Kind::Selectstart {
                    assert_eq!(ctx.target(), leaf);
                    assert!(ctx.event.bubbles() && ctx.event.cancelable());
                    if target == root && seen.borrow().len() == 2 {
                        ctx.prevent_default();
                    }
                }
                seen.borrow_mut().push(kind);
            })
            .unwrap();
    }
    let sample = |phase| ui::Contact {
        id: 42,
        device: ui::PointerDevice::Mouse,
        phase,
        position: [5., 8.],
        pressure: None,
        tilt: None,
    };
    for veto in [true, false] {
        let blocked = s.preview_pointer(sample(Start), 0, Default::default());
        assert_eq!(blocked, veto);
        if !blocked {
            s.dispatch(Input::Down(5, 8));
        }
        s.preview_pointer(sample(End), 0, Default::default());
        s.dispatch(Input::Up(5, 8));
        tree.flush_selection();
        assert_eq!(s.text_selection().is_none(), veto);
    }
    assert_eq!(
        log.take(),
        [
            Kind::Mousedown,
            Kind::Selectstart,
            Kind::Selectstart,
            Kind::Mousedown,
            Kind::Selectstart,
            Kind::Selectstart,
            Selectionchange
        ]
    );
    s.select_text((a, 0), (a, 2)).unwrap();
    tree.flush_selection();
    assert!(!s.preview_pointer(sample(Start), 0, Default::default()));
    s.preview_pointer(sample(End), 0, Default::default());
    assert_eq!(log.take(), [Selectionchange, Kind::Mousedown]);
    s.set_selectable(a, false).unwrap();
    assert!(!s.preview_pointer(sample(Start), 0, Default::default()));
    assert_eq!(log.take(), [Kind::Mousedown]);
}

#[test]
fn selectstart_does_not_follow_a_reused_physical_handle() {
    use ui::{PointerDevice, PointerPhase};
    let mut scene = ui::Scene::new(400, 200, 1.).unwrap();
    let label = || ui::Visual::Text("abcdef".into(), 16., 400, ui::Ink::Rgb(0));
    let old = node(&mut scene, label());
    let new = node(&mut scene, label());
    scene.render().unwrap();
    let tree = Rc::new(InputTree::default());
    let root = tree.mount(scene.root(), None).unwrap();
    let leaf = tree.mount(old, Some(root)).unwrap();
    scene.set_selectable(old, true).unwrap();
    tree.install(&mut scene);
    assert_eq!(tree.rebind_handle(old, new), Some(leaf));
    // The recycled physical handle belongs to a non-selectable replacement.
    scene.set_selectable(old, false).unwrap();
    scene.set_selectable(new, true).unwrap();
    let replacement = tree.mount(old, Some(root)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for kind in [Kind::Pointerdown, Kind::Selectstart] {
        let seen = log.clone();
        tree.router
            .listen(root, kind, Options::default(), move |_, ctx| {
                seen.borrow_mut().push((kind, ctx.target()));
            })
            .unwrap();
    }
    scene.preview_pointer(
        ui::Contact {
            id: 42,
            device: PointerDevice::Mouse,
            phase: PointerPhase::Start,
            position: [5., 8.],
            pressure: None,
            tilt: None,
        },
        0,
        Default::default(),
    );
    assert_eq!(log.take(), [(Kind::Pointerdown, replacement)]);
}
