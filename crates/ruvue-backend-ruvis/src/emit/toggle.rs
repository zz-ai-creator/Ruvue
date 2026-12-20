// Keep only logical identities across a commit. No mutable Scene borrow
// survives the synchronous, cancelable part of an opening operation.
#[derive(Default)]
pub struct ToggleQueue(RefCell<Vec<(Element, Data)>>);

impl ToggleQueue {
    fn payload(tree: &InputTree, opening: bool, source: Option<Handle>) -> Data {
        use ToggleState::{Closed, Open};
        Data::Toggle {
            old_state: if opening { Closed } else { Open },
            new_state: if opening { Open } else { Closed },
            source: source.and_then(|s| tree.element(s)),
        }
    }
    pub fn before(tree: &InputTree, h: Handle, opening: bool, source: Option<Handle>) -> bool {
        let Some(target) = tree.element(h) else {
            return true;
        };
        let event = Event::new(
            Kind::Beforetoggle,
            Self::payload(tree, opening, source),
            false,
            opening,
        )
        .unwrap();
        tree.router
            .dispatch(target, &event)
            .is_ok_and(|o| o.target_alive && !o.default_prevented)
    }
    pub fn push(&self, tree: &InputTree, h: Handle, opening: bool, source: Option<Handle>) {
        let Some(el) = tree.element(h) else { return };
        let mut queue = self.0.borrow_mut();
        let mut payload = Self::payload(tree, opening, source);
        // A later task supersedes the earlier one but keeps the first oldState.
        if let Some(i) = queue.iter().position(|(at, _)| *at == el)
            && let (
                _,
                Data::Toggle {
                    old_state: first, ..
                },
            ) = queue.remove(i)
            && let Data::Toggle { old_state, .. } = &mut payload
        {
            *old_state = first;
        }
        queue.push((el, payload));
    }
    // A projected popup can lose its physical handle at this commit. Deliver
    // its pending task while the logical path still exists, without flushing
    // unrelated elements or holding a queue borrow across user code.
    pub fn flush_target(&self, tree: &InputTree, h: Handle) {
        let Some(el) = tree.element(h) else { return };
        let payload = {
            let mut queue = self.0.borrow_mut();
            let Some(index) = queue.iter().position(|(at, _)| *at == el) else {
                return;
            };
            queue.remove(index).1
        };
        let event = Event::new(Kind::Toggle, payload, false, false).unwrap();
        let _ = tree.router.dispatch(el, &event);
    }
    pub fn flush(&self, tree: &InputTree) {
        let batch = self.0.take();
        for (el, payload) in batch {
            if tree.router.mounted(el) {
                let event = Event::new(Kind::Toggle, payload, false, false).unwrap();
                let _ = tree.router.dispatch(el, &event);
            }
        }
    }
}
