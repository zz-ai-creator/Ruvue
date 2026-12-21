fn primary(offer: &ui::DragOffer) -> Option<&ui::Transfer> {
    Some(offer.data())
}
