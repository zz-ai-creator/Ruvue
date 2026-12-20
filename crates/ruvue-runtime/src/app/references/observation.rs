//! On-demand geometry and style results from the UI thread.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleSnapshot {
    pub opacity: f32,
    pub z_index: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutObservation {
    pub rect: Option<DomRect>,
    pub intersection_rect: DomRect,
    pub intersection_ratio: f64,
    pub is_intersecting: bool,
}

#[derive(Default, Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ScrollBehavior {
    #[default]
    Auto,
    Instant,
    Smooth,
}
#[derive(Default, Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScrollOptions {
    pub left: Option<f64>,
    pub top: Option<f64>,
    pub behavior: ScrollBehavior,
}
impl LayoutObservation {
    pub fn clipped(rect: DomRect, [width, height]: [f32; 2]) -> Self {
        Self::intersect(rect, [0., 0., width.into(), height.into()])
    }
    pub fn intersect(rect: DomRect, [left, top, right, bottom]: [f64; 4]) -> Self {
        let x = rect.left.max(left);
        let y = rect.top.max(top);
        let w = rect.right.min(right) - x;
        let h = rect.bottom.min(bottom) - y;
        let is_intersecting = w >= 0. && h >= 0.;
        let intersection_rect = if is_intersecting {
            DomRect::new(x, y, w, h)
        } else {
            DomRect::new(0., 0., 0., 0.)
        };
        let area = (rect.width * rect.height).abs();
        let intersection_ratio = if area == 0. {
            if is_intersecting { 1. } else { 0. }
        } else {
            (intersection_rect.width * intersection_rect.height / area).clamp(0., 1.)
        };
        Self {
            rect: Some(rect),
            intersection_rect,
            intersection_ratio,
            is_intersecting,
        }
    }
}
#[test]
fn viewport_edges() {
    let clip = |x, w| LayoutObservation::clipped(DomRect::new(x, 2., w, 4.), [10., 10.]);
    assert_eq!(clip(-2., 4.).intersection_ratio, 0.5);
    assert!(clip(10., 2.).is_intersecting);
    assert_eq!(clip(10., 0.).intersection_ratio, 1.);
    assert!(!clip(11., 2.).is_intersecting);
}
