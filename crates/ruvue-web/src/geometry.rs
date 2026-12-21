use serde::Serialize;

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
    pub fn is_2d(&self) -> bool {
        true
    }
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
    pub fn to_float64_array(self) -> [f64; 16] {
        [
            self.a, self.b, 0., 0., self.c, self.d, 0., 0., 0., 0., 1., 0., self.e, self.f, 0., 1.,
        ]
    }
    pub fn to_float32_array(self) -> [f32; 16] {
        self.to_float64_array().map(|n| n as f32)
    }
    pub fn multiply(self, m: Self) -> Self {
        Self::new([
            self.a * m.a + self.c * m.b,
            self.b * m.a + self.d * m.b,
            self.a * m.c + self.c * m.d,
            self.b * m.c + self.d * m.d,
            self.a * m.e + self.c * m.f + self.e,
            self.b * m.e + self.d * m.f + self.f,
        ])
    }
    pub fn translate(self, x: f64, y: f64) -> Self {
        self.multiply(Self::new([1., 0., 0., 1., x, y]))
    }
    pub fn scale(self, x: f64, y: f64) -> Self {
        self.multiply(Self::new([x, 0., 0., y, 0., 0.]))
    }
    pub fn flip_x(self) -> Self {
        self.scale(-1., 1.)
    }
    pub fn flip_y(self) -> Self {
        self.scale(1., -1.)
    }
    pub fn skew_x(self, degrees: f64) -> Self {
        self.multiply(Self::new([1., 0., degrees.to_radians().tan(), 1., 0., 0.]))
    }
    pub fn skew_y(self, degrees: f64) -> Self {
        self.multiply(Self::new([1., degrees.to_radians().tan(), 0., 1., 0., 0.]))
    }
    pub fn scale_at(self, x: f64, y: f64, ox: f64, oy: f64) -> Self {
        if ox == 0. && oy == 0. {
            return self.scale(x, y);
        }
        self.translate(ox, oy).scale(x, y).translate(-ox, -oy)
    }
    pub fn multiply_self(&mut self, m: Self) -> &mut Self {
        *self = self.multiply(m);
        self
    }
    pub fn pre_multiply_self(&mut self, m: Self) -> &mut Self {
        *self = m.multiply(*self);
        self
    }
    pub fn translate_self(&mut self, x: f64, y: f64) -> &mut Self {
        *self = self.translate(x, y);
        self
    }
    pub fn scale_self(&mut self, x: f64, y: f64, ox: f64, oy: f64) -> &mut Self {
        *self = self.scale_at(x, y, ox, oy);
        self
    }
    pub fn rotate_self(&mut self, degrees: f64) -> &mut Self {
        *self = self.rotate(degrees);
        self
    }
    pub fn skew_x_self(&mut self, degrees: f64) -> &mut Self {
        *self = self.skew_x(degrees);
        self
    }
    pub fn skew_y_self(&mut self, degrees: f64) -> &mut Self {
        *self = self.skew_y(degrees);
        self
    }
    pub fn invert_self(&mut self) -> Option<&mut Self> {
        *self = self.inverse()?;
        Some(self)
    }
    pub fn rotate(self, degrees: f64) -> Self {
        let (s, c) = degrees.to_radians().sin_cos();
        self.multiply(Self::new([c, s, -s, c, 0., 0.]))
    }
    /// Only representable 2D inverses are returned.
    pub fn inverse(self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if !det.is_finite() || det == 0. {
            return None;
        }
        let result = [
            self.d / det,
            -self.b / det,
            -self.c / det,
            self.a / det,
            (self.c * self.f - self.d * self.e) / det,
            (self.b * self.e - self.a * self.f) / det,
        ];
        result
            .iter()
            .all(|v| v.is_finite())
            .then(|| Self::new(result))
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

#[test]
fn postmultiply_and_invert() {
    let m = DomMatrix::default()
        .translate(3., 4.)
        .scale(2., 3.)
        .rotate(90.);
    let p = DomPoint::new(1., 0.);
    let q = m.transform_point(p);
    assert_eq!(q, DomPoint::new(3., 7.));
    assert!((m.inverse().unwrap().transform_point(q).x - p.x).abs() < 1e-10);
    assert_eq!(m.to_float32_array()[12], 3.);
    assert!(m.scale(0., 0.).inverse().is_none());
}
