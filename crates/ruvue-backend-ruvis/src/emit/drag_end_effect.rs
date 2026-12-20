fn install_end(scene: &mut ui::Scene, tree: Rc<InputTree>) {
    scene.on_drag_end_effect(move |h, xy, result| {
        tree.end_drag(h, xy, Some(effect_name(result)), tree.drag_modifiers.get())
    });
}
