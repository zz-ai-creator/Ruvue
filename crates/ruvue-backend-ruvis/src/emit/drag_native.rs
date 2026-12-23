impl InputTree {
    pub fn install_drag(self: &Rc<Self>, scene: &mut ui::Scene) {
        self.drag_scale.set(scene.scale_factor().into());
        let tree = self.clone();
        scene.on_drag_start_with_modifiers(move |h, xy, offer, m| tree.start_drag(h, xy, offer, m));
        let tree = self.clone();
        scene.on_drag_move_with_modifiers(move |h, xy, m| { tree.move_drag(h, xy, m); });
        let tree = self.clone();
        scene.on_drag_end_with_modifiers(move |h, xy, effect, m| {
            tree.end_drag(h, xy, Some(effect_name(effect)), m)
        });
    }
}
