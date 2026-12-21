fn build_offer(
    offer: &mut ui::DragOffer,
    formats: Vec<ui::Transfer>,
    allowed: ui::DragEffects,
    explicit: bool,
) -> Result<(), ui::Error> {
    let next = if formats.is_empty() {
        ui::DragOffer::empty()
    } else {
        let mut items = formats.into_iter();
        ui::DragOffer::new(items.next().unwrap(), offer.preview().cloned())?
            .with_formats(items.collect())?
    };
    *offer = if explicit {
        next.with_allowed(allowed)
    } else {
        next
    };
    Ok(())
}
fn explicit_effects(view: &ui::DragView<'_>) -> bool {
    view.effect_allowed().is_some()
}
fn primary(offer: &ui::DragOffer) -> Option<&ui::Transfer> {
    offer.primary()
}
