use crate::input::InputTree;
use ruvis::ui::{self, taffy::prelude::*};
use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};
pub(super) fn area() -> (ui::Scene, Rc<InputTree>, ui::Handle, Element) {
    let mut scene = ui::Scene::new(320, 160, 1.25).unwrap();
    let tree = Rc::new(InputTree::default());
    tree.install_drag(&mut scene);
    let h = scene
        .append(
            scene.root(),
            Style {
                size: Size {
                    width: length(140.),
                    height: length(80.),
                },
                ..Default::default()
            },
            ui::Visual::Panel(ui::Ink::Rgb(0xff0000), 0.),
        )
        .unwrap();
    let el = tree.mount(h, None).unwrap();
    scene.render().unwrap();
    (scene, tree, h, el)
}
#[test]
fn across_scenes() {
    use ui::DragEffect::*;
    let (mut a, src, h, start) = area();
    let (mut b, dst, k, end) = area();
    a.listen_drag_source(
        h,
        ui::DragOffer::new(ui::Transfer::Text(String::new()), None).unwrap(),
    )
    .unwrap();
    src.router
        .listen(start, Kind::Dragstart, Default::default(), |_, ctx| {
            let store = ctx.data_transfer().unwrap();
            assert!(store.set_data("text", "Hello"));
            assert!(store.set_data("text/html", "<i>Hello</i>"));
            assert!(store.set_effect_allowed("copyMove"));
        })
        .unwrap();
    dst.observe_drop(&mut b, k).unwrap();
    let delivered = Rc::new(Cell::new(false));
    for kind in [Kind::Dragover, Kind::Drop] {
        let got = delivered.clone();
        dst.router
            .listen(end, kind, Default::default(), move |_, ctx| {
                let store = ctx.data_transfer().unwrap();
                assert_eq!(store.types(), ["text/plain", "text/html"]);
                assert_eq!(store.effect_allowed(), "copyMove");
                if kind == Kind::Drop {
                    got.set(true);
                    assert_eq!(store.get_data("text/html"), "<i>Hello</i>");
                    assert_eq!(store.drop_effect(), "move");
                } else {
                    assert!(store.get_data("text/html").is_empty());
                }
                ctx.prevent_default()
            })
            .unwrap();
    }
    a.dispatch(ui::Input::Down(10, 10));
    a.pointer_move(50, 30);
    let offer = a.drag_offer().unwrap().clone();
    for (shift, ctrl, result) in [
        (false, true, Some(Copy)),
        (true, true, None),
        (true, false, Some(Move)),
    ] {
        b.set_drag_modifiers(ui::ActivationModifiers {
            shift,
            ctrl,
            ..Default::default()
        });
        assert_eq!(b.drag_over_effect(&offer, [30, 20]), result);
        assert!(!delivered.get());
    }
    assert_eq!(b.drop_offer_effect(&offer, [30, 20]), Some(Move));
    assert!(delivered.get());
}
