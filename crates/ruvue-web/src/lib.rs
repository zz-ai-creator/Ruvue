//! Host-independent Web geometry and selector matching for Ruvue.
mod geometry;
mod selectors;

pub use geometry::{DomMatrix, DomPoint, DomRect};
pub use selectors::{Selector, Tree, UnsupportedSelector};
