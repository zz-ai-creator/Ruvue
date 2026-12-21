impl InputTree {
    pub fn seed_selection(&self, scene: &ui::Scene, h: Handle, el: Element) {
        if self.selection_observed.get()
            && let Some(s) = scene.editor_selection(h)
        {
            self.selections
                .borrow_mut()
                .offsets
                .insert(el, [s.anchor.1, s.caret.1]);
        }
    }
    pub fn observe_selection(self: &Rc<Self>, scene: &mut ui::Scene, enabled: bool) {
        if self.selection_observed.replace(enabled) == enabled {
            return;
        }
        if !enabled {
            scene.clear_selection_change();
            self.selections.replace(Selections::default());
            return;
        }
        for (&h, &(el, _)) in self.elements.borrow().iter() {
            self.seed_selection(scene, h, el);
        }
        let tree = self.clone();
        scene.on_selection_change(move |scene, change| {
            use ui::SelectionChange::*;
            let mut queue = tree.selections.borrow_mut();
            match change {
                Editor(h, snapshot) => {
                    let Some(el) = tree.element(h) else { return };
                    let Some(s) = snapshot else {
                        queue.offsets.remove(&el);
                        queue.drag = queue.drag.filter(|(at, _)| *at != el);
                        queue.released.retain(|at| *at != el);
                        queue.pending.retain(|&(at, _, _)| at != el);
                        return;
                    };
                    let offsets = [s.anchor.1, s.caret.1];
                    // Preedit alone is not a change of the committed selection.
                    if queue.offsets.insert(el, offsets) != Some(offsets) {
                        queue.queue(el, true, offsets[0] != offsets[1]);
                    }
                }
                Text(_) => {
                    if let Some(root) = tree.element(scene.root()) {
                        queue.queue(root, false, false)
                    }
                }
            }
        });
    }
}
