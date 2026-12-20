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
    s.edit(ui::Edit::Preedit("zh".into(), None));
    s.edit(ui::Edit::Cancel);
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
