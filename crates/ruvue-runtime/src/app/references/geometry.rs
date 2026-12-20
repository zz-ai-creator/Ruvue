use super::*;

/// A homogeneous point. A two-dimensional transform leaves z and w unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DomPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}
impl DomPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y, z: 0., w: 1. }
    }
    pub fn matrix_transform(self, m: DomMatrix) -> Self {
        m.transform_point(self)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DomMatrix {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}
impl Default for DomMatrix {
    fn default() -> Self {
        Self::new([1., 0., 0., 1., 0., 0.])
    }
}
impl DomMatrix {
    pub fn new([a, b, c, d, e, f]: [f64; 6]) -> Self {
        Self { a, b, c, d, e, f }
    }
    pub fn transform_point(self, p: DomPoint) -> DomPoint {
        DomPoint {
            x: self.a * p.x + self.c * p.y + self.e * p.w,
            y: self.b * p.x + self.d * p.y + self.f * p.w,
            ..p
        }
    }
}
#[test]
fn homogeneous_translation() {
    let m = DomMatrix::new([2., 0., 0., 3., 4., 5.]);
    assert_eq!(
        DomPoint::new(2., 1.).matrix_transform(m),
        DomPoint::new(8., 8.)
    );
    assert_eq!(
        m.transform_point(DomPoint {
            w: 0.,
            ..DomPoint::new(2., 1.)
        })
        .x,
        4.
    );
}
/// Logical viewport rectangle returned by the UI thread.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DomRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}
impl DomRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
            left: x.min(x + width),
            right: x.max(x + width),
            top: y.min(y + height),
            bottom: y.max(y + height),
        }
    }
}
#[test]
fn signed_edges() {
    let rect = DomRect::new(1.5, 4., -3., -2.);
    assert_eq!(
        [rect.left, rect.right, rect.top, rect.bottom],
        [-1.5, 1.5, 2., 4.]
    );
}
