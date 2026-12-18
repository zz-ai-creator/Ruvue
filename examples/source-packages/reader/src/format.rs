#[ruvue::export]
pub fn decimal(value: i32) -> String {
    itoa::Buffer::new().format(value).to_owned()
}
