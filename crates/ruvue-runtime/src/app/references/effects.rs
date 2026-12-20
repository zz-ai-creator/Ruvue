use super::*;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObservationKind {
    Resize,
    Intersection,
}
#[doc(hidden)]
pub struct LayoutSubscription {
    pub instance: u64,
    kind: ObservationKind,
    last: Option<LayoutObservation>,
    pub pending: Option<LayoutObservation>,
}
impl LayoutSubscription {
    pub fn new(instance: u64, kind: ObservationKind) -> Self {
        Self {
            instance,
            kind,
            last: None,
            pending: None,
        }
    }
    pub fn sample(&mut self, next: LayoutObservation) {
        let changed = self.last.is_none_or(|prev| match self.kind {
            ObservationKind::Resize => {
                (prev.rect.width, prev.rect.height) != (next.rect.width, next.rect.height)
            }
            ObservationKind::Intersection => prev.is_intersecting != next.is_intersecting,
        });
        self.last = Some(next);
        if changed {
            self.pending = Some(next)
        }
    }
}
pub struct LayoutObserver {
    target: WebElement,
    id: u32,
}
impl LayoutObserver {
    pub fn take_record(&self) -> Option<LayoutObservation> {
        if let WebValue::Layout(v) = self.target.call(WebOp::ReadObservation(self.id)) {
            Some(v)
        } else {
            None
        }
    }
}
impl Drop for LayoutObserver {
    fn drop(&mut self) {
        self.target.call(WebOp::Unobserve(self.id));
    }
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpacityKeyframe {
    pub opacity: f32,
}
pub struct WebAnimation {
    target: WebElement,
    id: u32,
}
impl Drop for WebAnimation {
    fn drop(&mut self) {
        self.target
            .host
            .release(self.target.instance, WebOp::CancelAnimation(self.id))
    }
}
impl WebAnimation {
    pub fn pause(&self) -> bool {
        self.target.test(WebOp::PauseAnimation(self.id, true))
    }
    pub fn play(&self) -> bool {
        self.target.test(WebOp::PauseAnimation(self.id, false))
    }
    pub fn cancel(&self) -> bool {
        self.target.test(WebOp::CancelAnimation(self.id))
    }
}
impl WebElement {
    pub fn observe(&self, kind: ObservationKind) -> Option<LayoutObserver> {
        if let WebValue::Number(n) = self.call(WebOp::Observe(kind)) {
            Some(LayoutObserver {
                target: self.clone(),
                id: n as u32,
            })
        } else {
            None
        }
    }
    pub fn animate(&self, frames: [OpacityKeyframe; 2], duration_ms: u32) -> Option<WebAnimation> {
        if let WebValue::Number(n) = self.call(WebOp::Animate(frames, duration_ms, 0)) {
            Some(WebAnimation {
                target: self.clone(),
                id: n as u32,
            })
        } else {
            None
        }
    }
}
#[test]
fn sample_on_threshold_crossings() {
    let mut sub = LayoutSubscription::new(2, ObservationKind::Intersection);
    for (x, changed) in [
        (0., true),
        (2., false),
        (10., false),
        (11., true),
        (12., false),
        (1., true),
    ] {
        sub.sample(LayoutObservation::clipped(
            DomRect::new(x, 0., 3., 3.),
            [10., 10.],
        ));
        assert_eq!(sub.pending.take().is_some(), changed);
    }
}
