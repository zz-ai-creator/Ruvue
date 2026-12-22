//! Host-independent DOM events, Web geometry and selector matching for Ruvue.
pub mod events;
mod geometry;
pub mod range;
mod selectors;

pub use geometry::{DomMatrix, DomPoint, DomRect};
pub use selectors::{Selector, Tree, UnsupportedSelector};
