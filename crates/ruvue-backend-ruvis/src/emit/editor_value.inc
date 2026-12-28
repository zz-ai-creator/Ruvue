    fn assign_value(&self, live: &Live, scene: &mut Scene, node: &Mounted, value: &str) -> bool {
        match scene.set_editor_value(node.handle, value) {
            Err(_) => false,
            Ok(false) => true,
            Ok(true) => {
                let Some(editor) = scene.editor(node.handle).filter(|e| !e.is_password()) else {return false};
                live.native_events.tree.record_assignment(node.handle, editor.text().to_owned());
                node.reset_editor.set(false);
                self.effects.borrow_mut().directions.remove(&node.instance);
                self.web_dirty.set(true);
                true
            }
        }
    }
    fn apply_editor_writes(&self, live: &Live, scene: &mut Scene) {
        let tree = &live.native_events.tree;
        for (id, el, h) in tree.take_key_assignments() {
            if tree.element(h) == Some(el) && let Some((_, node)) = live.by_instance(id)
                && node.handle == h {
                node.reset_editor.set(false);
                self.effects.borrow_mut().directions.remove(&id);
            }
        }
        for (id, el, h, value) in tree.take_writes() {
            if tree.element(h) == Some(el) && let Some((_, node)) = live.by_instance(id)
                && node.handle == h {
                self.assign_value(live, scene, node, &value);
            }
        }
    }
