//! Constants shared by the host and generated Web bindings.
pub struct WebChanges;
macro_rules! contract {
    ($($name:ident : $ty:ty = $value:literal),+ $(,)?) => {
        impl WebChanges { $(pub const $name:$ty=$value;)+ }
        pub const SCRIPT:&str=concat!($("const ",stringify!($name),"=",stringify!($value),";",)+);
    }
}
contract! {
    FRAME: u8 = 1,
    LAYOUT: u8 = 2,
    INPUT: u8 = 4,
    VIEWPORT: u8 = 8,
    WINDOW: u8 = 16,
    CLIPBOARD: u8 = 32,
    PERFORMANCE: u8 = 64,
    MAX_FRAMES: usize = 256,
    MAX_PIXELS: u64 = 262144,
    MAX_DASH: usize = 1024,
    MAX_DETAIL: usize = 65536,
}
