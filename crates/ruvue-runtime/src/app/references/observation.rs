//! On-demand geometry and style results from the UI thread.
use super::*;

/// Resolved physical placement in logical viewport units. Both boxes belong
/// to the last visible layout, before device-pixel snapping.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct OverlayGeometry {
    pub side: &'static str,
    pub anchor: DomRect,
    pub bounds: DomRect,
}

/// Last visible placement of an anchored overlay with an ordered candidate list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct OverlaySelection {
    /// Zero-based position in the list, before shifting and pixel snapping.
    pub index: usize,
    /// Physical side: top, right, bottom or left.
    pub side: &'static str,
    /// Cross-axis alignment: min (left or top), center or max (right or bottom).
    pub align: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleSnapshot {
    /// Used CSS width before transforms, in logical pixels. No value without
    /// a committed layout box. The script host keeps its existing subset.
    #[serde(skip)]
    pub width: Option<f32>,
    /// Used CSS height in the same box sizing as width.
    #[serde(skip)]
    pub height: Option<f32>,
    pub opacity: f32,
    /// Numeric fallback retained for existing callers. Use z_index_auto to
    /// distinguish the initial value from an explicit stacking context at 0.
    pub z_index: i32,
    pub z_index_auto: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutObservation {
    /// Untransformed content relative to the padding edge of the observed box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_rect: Option<DomRect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_content_size: Option<[u32; 2]>,
    pub time: f64,
    pub root_bounds: DomRect,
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
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ScrollAlignment {
    Start,
    Center,
    End,
    Nearest,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScrollIntoViewOptions {
    pub behavior: ScrollBehavior,
    pub block: ScrollAlignment,
    pub inline: ScrollAlignment,
}
impl Default for ScrollIntoViewOptions {
    fn default() -> Self {
        Self {
            behavior: ScrollBehavior::Auto,
            block: ScrollAlignment::Start,
            inline: ScrollAlignment::Nearest,
        }
    }
}
impl ScrollAlignment {
    #[doc(hidden)]
    pub fn distance(self, start: f32, len: f32, size: f32) -> f64 {
        let end = start + len - size;
        f64::from(match self {
            Self::Start => start,
            Self::Center => (start + end) / 2.,
            Self::End => end,
            Self::Nearest if start * end <= 0. => 0.,
            Self::Nearest if start.abs() < end.abs() => start,
            Self::Nearest => end,
        })
    }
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
        Self::from_intersection(
            rect,
            DomRect::new(left, top, (right - left).max(0.), (bottom - top).max(0.)),
            (w >= 0. && h >= 0.).then(|| DomRect::new(x, y, w, h)),
            0.,
        )
    }
    /// Some includes touching edges. None means clipping removed the entire box.
    #[doc(hidden)]
    pub fn from_intersection(
        rect: DomRect,
        root_bounds: DomRect,
        overlap: Option<DomRect>,
        time: f64,
    ) -> Self {
        let is_intersecting = overlap.is_some();
        let intersection_rect = overlap.unwrap_or_else(|| DomRect::new(0., 0., 0., 0.));
        let area = (rect.width * rect.height).abs();
        let intersection_ratio = if area == 0. {
            if is_intersecting { 1. } else { 0. }
        } else {
            (intersection_rect.width * intersection_rect.height / area).clamp(0., 1.)
        };
        Self {
            time,
            root_bounds,
            content_rect: None,
            device_content_size: None,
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
