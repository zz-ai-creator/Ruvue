pub fn item_delivery_cents(count: u32) -> u64 {
    delivery_cents(u64::from(count) * 2500)
}

/// Standard delivery is free for orders of at least $50.
pub fn delivery_cents(subtotal_cents: u64) -> u64 {
    if subtotal_cents >= 5000 { 0 } else { 500 }
}

#[test]
fn free_shipping_threshold() {
    assert_eq!(delivery_cents(4999), 500);
    assert_eq!(delivery_cents(5000), 0);
}
