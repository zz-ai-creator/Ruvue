use super::*;

// Capture requests become effective just before the next pointer event.
// Never hold a stream borrow while running application code.
pub(super) struct Stream {
    pub(super) root: Element,
    last: Pointer,
    hit: Element,
    current: Option<Element>,
    pending: Option<Element>,
    pub(super) busy: bool,
}

impl Router {
    fn root_of(&self, mut at: Element) -> Result<Element, Error> {
        let nodes = self.nodes.borrow();
        while let Some(p) = nodes.get(&at).ok_or(Error::Unmounted)?.parent {
            at = p;
        }
        Ok(at)
    }

    pub fn set_pointer_capture(&self, at: Element, id: i32) -> Result<(), Error> {
        let root = self.root_of(at)?;
        let mut map = self.pointers.borrow_mut();
        let s = map
            .get_mut(&id)
            .filter(|s| s.root == root)
            .ok_or(Error::InactivePointer)?;
        if s.last.buttons != 0 {
            s.pending = Some(at);
        }
        Ok(())
    }
    pub fn pending_capture(&self, id: i32) -> Option<Element> {
        self.pointers
            .borrow()
            .get(&id)?
            .pending
            .filter(|h| self.nodes.borrow().contains_key(h))
    }
    pub fn has_pointer_capture(&self, at: Element, id: i32) -> bool {
        self.nodes.borrow().contains_key(&at)
            && self
                .pointers
                .borrow()
                .get(&id)
                .is_some_and(|s| s.pending == Some(at))
    }
    pub fn release_pointer_capture(&self, at: Element, id: i32) -> Result<(), Error> {
        self.root_of(at)?;
        let mut map = self.pointers.borrow_mut();
        let s = map.get_mut(&id).ok_or(Error::InactivePointer)?;
        if s.pending == Some(at) {
            s.pending = None
        }
        Ok(())
    }
    fn capture_change(&self, mut p: Pointer) {
        p.movement_x = 0.;
        p.movement_y = 0.;
        let (old, next, root) = {
            let mut map = self.pointers.borrow_mut();
            let s = map.get_mut(&p.pointer_id).unwrap();
            s.pending = s.pending.filter(|h| self.nodes.borrow().contains_key(h));
            (s.current, s.pending, s.root)
        };
        if old == next {
            return;
        }
        if let Some(h) = old {
            let target = if self.nodes.borrow().contains_key(&h) {
                h
            } else {
                root
            };
            let lost = Event::new(Kind::Lostpointercapture, Data::Pointer(p), true, false).unwrap();
            let _ = self.dispatch(target, &lost);
        }
        let next = next.filter(|h| self.nodes.borrow().contains_key(h));
        self.pointers
            .borrow_mut()
            .get_mut(&p.pointer_id)
            .unwrap()
            .current = next;
        if let Some(h) = next {
            let got = Event::new(Kind::Gotpointercapture, Data::Pointer(p), true, false).unwrap();
            let _ = self.dispatch(h, &got);
        }
    }

    /// Route one contact edge. The hit is independent of the capture override.
    /// Hover-only movement never creates an active button stream.
    pub fn pointer_edge(&self, hit: Element, kind: Kind, p: Pointer) -> Result<Outcome, Error> {
        use Kind::{Pointercancel, Pointerdown, Pointermove, Pointerup};
        if !matches!(kind, Pointerdown | Pointermove | Pointerup | Pointercancel) {
            return Err(Error::WrongInterface);
        }
        let event = Event::new(kind, Data::Pointer(p), true, kind != Pointercancel)?;
        let root = self.root_of(hit)?;
        let id = p.pointer_id;
        {
            let mut map = self.pointers.borrow_mut();
            if let Some(s) = map.get_mut(&id) {
                if s.busy || kind == Pointerdown {
                    return Err(Error::Reentrant);
                }
                if s.root != root {
                    return Err(Error::InactivePointer);
                }
                s.busy = true;
                s.last = p;
                s.hit = hit;
            } else if kind == Pointerdown {
                map.insert(
                    id,
                    Stream {
                        root,
                        last: p,
                        hit,
                        current: None,
                        pending: matches!(p.pointer_type, "touch" | "pen").then_some(hit),
                        busy: true,
                    },
                );
            } else if kind == Pointermove {
                drop(map);
                return self.dispatch(hit, &event);
            } else {
                return Err(Error::InactivePointer);
            }
        }
        if kind != Pointerdown {
            self.capture_change(p)
        }
        let target = self.pointers.borrow()[&id]
            .current
            .filter(|h| self.nodes.borrow().contains_key(h))
            .unwrap_or(hit);
        let result = self.dispatch(target, &event);
        if matches!(kind, Pointerup | Pointercancel) {
            self.pointers.borrow_mut().get_mut(&id).unwrap().pending = None;
            self.capture_change(p);
            self.pointers.borrow_mut().remove(&id);
        } else {
            if self.nodes.borrow().contains_key(&root) {
                self.pointers.borrow_mut().get_mut(&id).unwrap().busy = false;
            } else {
                self.pointers.borrow_mut().remove(&id);
            }
        }
        result
    }
    /// Cancel all active contacts on window deactivation in pointer ID order.
    pub fn cancel_pointers(&self) {
        let mut ids: Vec<_> = self.pointers.borrow().keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Some((root, mut p)) = self.pointers.borrow().get(&id).map(|s| {
                (
                    if self.nodes.borrow().contains_key(&s.hit) {
                        s.hit
                    } else {
                        s.root
                    },
                    s.last,
                )
            }) else {
                continue;
            };
            p.buttons = 0;
            p.pressure = 0.;
            p.movement_x = 0.;
            p.movement_y = 0.;
            let _ = self.pointer_edge(root, Kind::Pointercancel, p);
        }
    }
}

impl Router {
    /// Boundary events compare both paths before any listener can change the tree.
    pub fn pointer_boundary(&self, old: Option<Element>, next: Option<Element>, p: Pointer) {
        if old == next {
            return;
        }
        let path = |mut cur: Option<Element>| {
            let nodes = self.nodes.borrow();
            let mut path = Vec::new();
            while let Some(at) = cur {
                let Some(node) = nodes.get(&at) else { break };
                path.push(at);
                cur = node.parent;
            }
            path
        };
        let mut exits = path(old);
        let mut entries = path(next);
        let old = exits.first().copied();
        let next = entries.first().copied();
        while !exits.is_empty() && exits.last() == entries.last() {
            exits.pop();
            entries.pop();
        }
        let emit = |target, kind, related, is_mouse| {
            let data = Pointer {
                related_target: related,
                movement_x: 0.,
                movement_y: 0.,
                ..p
            };
            let payload = if is_mouse {
                Data::Mouse(data)
            } else {
                Data::Pointer(data)
            };
            let spec = Kind::spec(kind);
            let ev = Event::new(
                kind,
                payload,
                spec.bubbles == Flag::Yes,
                spec.cancelable == Flag::Yes,
            )
            .unwrap();
            let _ = self.dispatch(target, &ev);
        };
        for mouse in [false, true] {
            if mouse && p.pointer_type != "mouse" {
                continue;
            }
            let [out, leave, over, enter] = if mouse {
                [
                    Kind::Mouseout,
                    Kind::Mouseleave,
                    Kind::Mouseover,
                    Kind::Mouseenter,
                ]
            } else {
                [
                    Kind::Pointerout,
                    Kind::Pointerleave,
                    Kind::Pointerover,
                    Kind::Pointerenter,
                ]
            };
            if let Some(at) = old {
                emit(at, out, next, mouse)
            }
            for &at in &exits {
                emit(at, leave, next, mouse)
            }
            if let Some(at) = next {
                emit(at, over, old, mouse)
            }
            for &at in entries.iter().rev() {
                emit(at, enter, old, mouse)
            }
        }
    }
}
