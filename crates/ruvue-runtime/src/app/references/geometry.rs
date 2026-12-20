use super::*;

/// A copied logical layout rectangle. No forced reflow or visual transform.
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
impl ElementRef {
    pub fn layout_rect(&self) -> Option<DomRect> {
        let [x, y, w, h] = self.snapshot()?.bounds?.map(f64::from);
        Some(DomRect::new(x, y, w, h))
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
