impl InputTree {
    pub fn install_drag(self: &Rc<Self>, scene: &mut ui::Scene) {
        self.drag_scale.set(scene.scale_factor().into());
        let tree = self.clone();
        // Without source snapshots only modifiers delivered to this window are known.
        scene.on_drag_start(move |h, xy, offer| {
            tree.start_drag(h, xy, offer, tree.drag_modifiers.get())
        });
        let tree = self.clone();
        scene.on_drag_move(move |h, xy| { tree.move_drag(h, xy, tree.drag_modifiers.get()); });
        install_end(scene, self.clone());
    }
}
