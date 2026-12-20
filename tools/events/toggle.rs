use crate::input::{InputTree, ToggleQueue};
use ruvis::ui::{self, taffy::prelude::Style};
use ruvue_runtime::events::*;
use std::{cell::RefCell, rc::Rc};

#[test]
fn toggle_cancel_merge_and_remount() {
    let mut scene = ui::Scene::new(200, 100, 1.).unwrap();
    let mut child = || {
        scene
            .append(scene.root(), Style::default(), ui::Visual::Empty)
            .unwrap()
    };
    let (panel, button) = (child(), child());
    let tree = InputTree::default();
    let root = tree.mount(scene.root(), None).unwrap();
    let target = tree.mount(panel, Some(root)).unwrap();
    let opener = tree.mount(button, Some(root)).unwrap();
    let queue = Rc::new(ToggleQueue::default());
    let observed = Rc::new(RefCell::new(vec![]));
    for kind in [Kind::Beforetoggle, Kind::Toggle] {
        tree.router
            .listen(root, kind, Options::default(), |_, _| {
                panic!("must not bubble")
            })
            .unwrap();
        let log = observed.clone();
        tree.router
            .listen(target, kind, Options::default(), move |_, ctx| {
                let Data::Toggle {
                    old_state,
                    new_state,
                    source,
                } = ctx.event.data()
                else {
                    panic!()
                };
                ctx.prevent_default();
                log.borrow_mut().push((
                    kind,
                    *old_state,
                    *new_state,
                    *source,
                    ctx.event.default_prevented(),
                ));
            })
            .unwrap();
    }
    assert!(!ToggleQueue::before(&tree, panel, true, Some(button)));
    assert!(ToggleQueue::before(&tree, panel, false, Some(button)));
    queue.push(&tree, panel, false, Some(button));
    queue.push(&tree, panel, true, None);
    assert_eq!(observed.borrow().len(), 2);
    queue.flush(&tree);
    use ToggleState::{Closed, Open};
    assert_eq!(
        observed.take(),
        [
            (Kind::Beforetoggle, Closed, Open, Some(opener), true),
            (Kind::Beforetoggle, Open, Closed, Some(opener), false),
            (Kind::Toggle, Open, Open, None, false)
        ]
    );
    queue.push(&tree, panel, false, Some(button));
    tree.remove(panel);
    let new_target = tree.mount(panel, Some(root)).unwrap();
    tree.router
        .listen(new_target, Kind::Toggle, Options::default(), |_, _| {
            panic!("stale task")
        })
        .unwrap();
    queue.flush(&tree);
    assert!(observed.borrow().is_empty());
}
