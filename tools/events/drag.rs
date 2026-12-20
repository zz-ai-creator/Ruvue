use crate::input::InputTree;
use ruvis::ui::{self, taffy::prelude::*};
use ruvue_runtime::events::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
#[test]
fn scoped_drag() {
    use Kind::*;
    let mut s = ui::Scene::new(400, 120, 1.25).unwrap();
    let t = Rc::new(InputTree::default());
    t.install_drag(&mut s);
    let mut panel = |x: f32| {
        let mut style = Style {
            position: Position::Absolute,
            size: Size {
                width: length(120.),
                height: length(64.),
            },
            ..Default::default()
        };
        style.inset.left = length(x);
        let h = s
            .append(
                s.root(),
                style,
                ui::Visual::Panel(ui::Ink::Rgb(0xffffff), 0.),
            )
            .unwrap();
        (h, t.mount(h, None).unwrap())
    };
    let (a, source) = panel(0.);
    let (b, target) = panel(190.);
    s.render().unwrap();
    s.listen_drag_source(
        a,
        ui::DragOffer::new(ui::Transfer::Text("base".into()), None).unwrap(),
    )
    .unwrap();
    t.observe_drop(&mut s, b).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let round = Rc::new(Cell::new(0));
    for kind in [
        Dragstart, Drag, Dragend, Dragenter, Dragover, Dragleave, Drop,
    ] {
        let dest = matches!(kind, Dragenter | Dragover | Dragleave | Drop);
        let out = log.clone();
        let n = round.clone();
        t.router
            .listen(
                if dest { target } else { source },
                kind,
                Options::default(),
                move |_, c| {
                    let Data::Drag { mouse, transfer } = c.event.data() else {
                        panic!()
                    };
                    assert!(!c.set_clipboard_text("wrong"));
                    let store = c.data_transfer().unwrap();
                    if kind == Dragstart {
                        assert_eq!(store.get_data("Text"), "base");
                        assert!(store.set_effect_allowed("copyMove"));
                        assert!(store.set_data("text/html", "<b>text</b>"));
                        if n.get() == 0 {
                            assert!(store.set_data("TEXT/PLAIN", "updated"));
                            assert_eq!(store.get_data("text/plain"), "updated");
                        }
                        if n.get() == 2 {
                            c.prevent_default();
                        }
                    } else {
                        assert!(!store.set_data("text", "wrong"));
                        if kind != Drop {
                            assert!(store.get_data("text").is_empty());
                        }
                    }
                    if kind == Dragover {
                        assert_eq!(store.types(), ["text/plain", "text/html"]);
                        assert_eq!(store.effect_allowed(), "copyMove");
                        assert!(store.set_drop_effect(if n.get() == 4 { "link" } else { "move" }));
                    }
                    if kind == Dragend {
                        assert_eq!(
                            store.drop_effect(),
                            if n.get() == 0 { "move" } else { "none" }
                        );
                    }
                    if kind == Drop {
                        assert_eq!(store.get_data("text/html"), "<b>text</b>");
                        assert_eq!(store.drop_effect(), "move");
                        assert_eq!(mouse.client_x, 200.);
                        assert_eq!(
                            store.get_data("text/plain"),
                            if n.get() == 0 { "updated" } else { "base" }
                        );
                    }
                    if kind == Dragover || (kind == Drop && n.get() == 0) {
                        c.prevent_default();
                    }
                    assert_eq!(transfer.dropped, kind == Dragend && n.get() == 0);
                    out.borrow_mut().push(kind);
                },
            )
            .unwrap();
    }
    for i in 0..5 {
        round.set(i);
        s.dispatch(ui::Input::Down(10, 10));
        s.pointer_move(250, 12);
        if i == 3 {
            assert!(s.route_key(&ui::KeyInput {
                pressed: true,
                key: "Escape".into(),
                ..Default::default()
            }));
        }
        s.dispatch(ui::Input::Up(250, 12));
        let events = log.take();
        if i == 4 {
            assert_eq!(
                events,
                [
                    Dragstart, Dragenter, Dragover, Drag, Dragover, Dragleave, Dragend
                ]
            );
        } else if i == 3 {
            assert_eq!(events, [Dragstart, Dragenter, Dragover, Dragleave, Dragend]);
        } else if i == 2 {
            assert_eq!(events, [Dragstart]);
        } else {
            assert_eq!(
                events,
                [
                    Dragstart, Dragenter, Dragover, Drag, Dragover, Drop, Dragend
                ]
            );
        }
    }
}
