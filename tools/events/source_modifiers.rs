use ruvis::ui::{self, ActivationModifiers as Mods};
use ruvue_runtime::events::{Data, Kind};
use std::{cell::RefCell, rc::Rc};

#[test]
fn drag_uses_source_samples_without_window_key_events() {
    let (mut scene, tree, h, el) = crate::effects::area();
    scene
        .listen_drag_source(
            h,
            ui::DragOffer::new(ui::Transfer::Text("item".into()), None).unwrap(),
        )
        .unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    for kind in [Kind::Dragstart, Kind::Drag, Kind::Dragend] {
        let log = log.clone();
        tree.router
            .listen(el, kind, Default::default(), move |_, ctx| {
                let Data::Drag { mouse, .. } = ctx.event.data() else {
                    panic!("expected drag")
                };
                let m = mouse.modifiers;
                log.borrow_mut()
                    .push((kind, [m.shift_key, m.ctrl_key, m.alt_key, m.meta_key]));
            })
            .unwrap();
    }
    // Do not install raw preview. A forwarded sample must be sufficient.
    scene.dispatch(ui::Input::Down(10, 10));
    scene.set_drag_modifiers(Mods {
        ctrl: true,
        ..Default::default()
    });
    scene.pointer_move(50, 30);
    scene.set_drag_modifiers(Mods {
        shift: true,
        ..Default::default()
    });
    scene.pointer_move(70, 30);
    scene.set_drag_modifiers(Mods {
        alt: true,
        ..Default::default()
    });
    scene.cancel_drag();
    assert_eq!(
        &*log.borrow(),
        &[
            (Kind::Dragstart, [false, true, false, false]),
            (Kind::Drag, [true, false, false, false]),
            (Kind::Dragend, [true, false, false, false]),
        ]
    );
    log.borrow_mut().clear();
    scene.dispatch(ui::Input::Down(10, 10));
    scene.pointer_move(50, 30);
    scene.set_drag_modifiers(Mods {
        meta: true,
        ..Default::default()
    });
    scene.dispatch(ui::Input::Up(70, 30));
    assert_eq!(
        &*log.borrow(),
        &[
            (Kind::Dragstart, [false, false, true, false]),
            (Kind::Drag, [false, false, false, true]),
            (Kind::Dragend, [false, false, false, true]),
        ]
    );
}
