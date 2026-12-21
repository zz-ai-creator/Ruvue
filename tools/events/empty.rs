use crate::effects::area;
use ruvis::ui;
use ruvue_runtime::events::*;
use std::{cell::Cell, rc::Rc};
#[test]
fn empty_payload_and_explicit_empty_text_are_distinct() {
    for explicit in [false, true] {
        let (mut a, src, h, start) = area();
        let (mut b, dst, k, end) = area();
        a.listen_drag_source(h, ui::DragOffer::empty()).unwrap();
        src.router
            .listen(start, Kind::Dragstart, Default::default(), move |_, ctx| {
                let store = ctx.data_transfer().unwrap();
                assert!(store.types().is_empty());
                if explicit {
                    assert!(store.set_data("text/plain", ""));
                    assert!(store.set_effect_allowed("all"));
                }
            })
            .unwrap();
        dst.observe_drop(&mut b, k).unwrap();
        let called = Rc::new(Cell::new(0));
        for kind in [Kind::Dragover, Kind::Drop] {
            let hits = called.clone();
            dst.router
                .listen(end, kind, Default::default(), move |_, ctx| {
                    let store = ctx.data_transfer().unwrap();
                    if explicit {
                        assert_eq!(store.types(), ["text/plain"]);
                        assert_eq!(store.effect_allowed(), "all");
                    } else {
                        assert!(store.types().is_empty());
                        assert_eq!(store.effect_allowed(), "uninitialized");
                    }
                    hits.set(hits.get() + 1);
                    ctx.prevent_default();
                })
                .unwrap();
        }
        a.dispatch(ui::Input::Down(10, 10));
        a.pointer_move(50, 30);
        let offer = a.drag_offer().unwrap().clone();
        assert_eq!(offer.primary().is_some(), explicit);
        assert_eq!(
            b.drop_offer_effect(&offer, [30, 20]),
            Some(ui::DragEffect::Copy)
        );
        assert_eq!(called.get(), 2);
    }
}
