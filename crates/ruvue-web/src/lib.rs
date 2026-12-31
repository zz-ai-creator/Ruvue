//! Host-independent DOM events, Web geometry and selector matching for Ruvue.
pub mod events;
mod geometry;
#[doc(hidden)]
pub mod resource;
mod urls;
pub use urls::{TypeError, Url, UrlSearchParams};
pub mod range;
mod selectors;

pub use geometry::{DomMatrix, DomPoint, DomRect};
pub use selectors::{Selector, Tree, UnsupportedSelector};

#[doc(hidden)]
pub fn valid_font_family(family: &str) -> bool {
    family.len() <= 64
        && family
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
        && family
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !matches!(
            family.to_ascii_lowercase().as_str(),
            "arial"
                | "consolas"
                | "serif"
                | "sans-serif"
                | "monospace"
                | "cursive"
                | "fantasy"
                | "system-ui"
                | "ui-serif"
                | "ui-sans-serif"
                | "ui-monospace"
                | "ui-rounded"
                | "emoji"
                | "math"
                | "fangsong"
                | "inherit"
                | "initial"
                | "revert"
                | "revert-layer"
                | "unset"
                | "default"
        )
}
