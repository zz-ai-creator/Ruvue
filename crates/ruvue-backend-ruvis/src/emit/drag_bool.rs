fn configure_offer(session: &DragSession, offer: &mut ui::DragOffer) -> Result<(), ui::Error> {
    if let Some(text) = session.replacement_text() {
        *offer = ui::DragOffer::new(ui::Transfer::Text(text), offer.preview().cloned())?;
    }
    Ok(())
}
fn install_end(scene: &mut ui::Scene, tree: Rc<InputTree>) {
    scene.on_drag_end(move |h, xy, result| {
        tree.end_drag(
            h,
            xy,
            (!result).then_some("none"),
            tree.drag_modifiers.get(),
        )
    });
}
