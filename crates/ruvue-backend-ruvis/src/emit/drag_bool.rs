fn configure_offer(session: &DragSession, offer: &mut ui::DragOffer) -> Result<(), ui::Error> {
    if let Some(text) = session.replacement_text() {
        *offer = ui::DragOffer::new(ui::Transfer::Text(text), offer.preview().cloned())?;
    }
    Ok(())
}
fn install_end(scene: &mut ui::Scene, tree: Rc<InputTree>) {
    scene.on_drag_end(move |h, xy, accepted| {
        if let Some((_, session)) = tree.drag_source.take()
            && let Some(el) = tree.element(h)
        {
            if !accepted {
                session.cancel()
            }
            let mouse = point(
                xy.map(f64::from),
                tree.drag_scale.get(),
                tree.drag_modifiers.get(),
            );
            let _ = session.dispatch(&tree.router, el, Kind::Dragend, mouse);
        }
    });
}
