fn build_offer(
    offer: &mut ui::DragOffer,
    formats: Vec<ui::Transfer>,
    allowed: ui::DragEffects,
    _: bool,
) -> Result<(), ui::Error> {
    let mut formats = formats.into_iter();
    let first = formats
        .next()
        .unwrap_or_else(|| ui::Transfer::Text(String::new()));
    *offer = ui::DragOffer::new(first, offer.preview().cloned())?
        .with_formats(formats.collect())?
        .with_allowed(allowed);
    Ok(())
}
fn explicit_effects(_: &ui::DragView<'_>) -> bool {
    true
}
