//! Immutable observations from a single frame. No layout or animation flush.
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
    pub rect: DomRect,
    pub intersection_rect: DomRect,
    pub intersection_ratio: f64,
    pub is_intersecting: bool,
}

impl LayoutObservation {
    fn clipped(rect: DomRect, [width, height]: [f32; 2]) -> Self {
        let x = rect.left.max(0.);
        let y = rect.top.max(0.);
        let w = rect.right.min(width.into()) - x;
        let h = rect.bottom.min(height.into()) - y;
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
            rect,
            intersection_rect,
            intersection_ratio,
            is_intersecting,
        }
    }
}
impl ElementRef {
    pub fn class_list(&self) -> Option<Vec<String>> {
        let state = self.host.0.lock().unwrap();
        let m = state
            .index
            .iter()
            .find(|m| !m.is_alias && m.node.instance == self.instance)?;
        let mut seen = std::collections::HashSet::new();
        Some(
            m.classes
                .iter()
                .filter(|name| seen.insert(*name))
                .cloned()
                .collect(),
        )
    }
    pub fn style_snapshot(&self) -> Option<StyleSnapshot> {
        let state = self.host.0.lock().unwrap();
        state
            .index
            .iter()
            .find(|m| !m.is_alias && m.node.instance == self.instance)?
            .style
    }
    pub fn observe_layout(&self) -> Option<LayoutObservation> {
        let state = self.host.0.lock().unwrap();
        let [x, y, w, h] = state
            .index
            .iter()
            .find(|m| m.node.instance == self.instance && m.id == self.id)?
            .node
            .bounds?
            .map(f64::from);
        Some(LayoutObservation::clipped(
            DomRect::new(x, y, w, h),
            state.view.as_ref()?.logical,
        ))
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
