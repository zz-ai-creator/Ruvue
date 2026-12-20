use super::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObservationKind {
    Resize,
    Intersection(Vec<f64>),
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
    pub fn no_box(&mut self) {
        match self.kind {
            ObservationKind::Intersection(_) => self.sample(LayoutObservation {
                rect: None,
                intersection_rect: DomRect::new(0., 0., 0., 0.),
                intersection_ratio: 0.,
                is_intersecting: false,
            }),
            ObservationKind::Resize => {
                self.last = None;
                self.pending = None;
            }
        }
    }
    pub fn sample(&mut self, next: LayoutObservation) {
        let changed = self.last.is_none_or(|prev| match &self.kind {
            ObservationKind::Resize => {
                prev.rect.map(|r| (r.width, r.height)) != next.rect.map(|r| (r.width, r.height))
            }
            ObservationKind::Intersection(thresholds) => {
                prev.is_intersecting != next.is_intersecting
                    || thresholds
                        .iter()
                        .any(|&t| (prev.intersection_ratio >= t) != (next.intersection_ratio >= t))
            }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Running,
    Paused,
}
impl WebAnimation {
    pub fn current_time(&self) -> Option<f64> {
        if let WebValue::Number(t) = self.target.call(WebOp::AnimationTime(self.id)) {
            Some(t)
        } else {
            None
        }
    }
    pub fn play_state(&self) -> Option<PlaybackState> {
        if let WebValue::Bool(paused) = self.target.call(WebOp::AnimationPaused(self.id)) {
            Some(if paused {
                PlaybackState::Paused
            } else {
                PlaybackState::Running
            })
        } else {
            None
        }
    }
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
        if let WebValue::Number(n) = self.call(WebOp::Observe(kind, 0)) {
            Some(LayoutObserver {
                target: self.clone(),
                id: n as u32,
            })
        } else {
            None
        }
    }
    pub fn animate(
        &self,
        frames: impl Into<Vec<OpacityKeyframe>>,
        duration_ms: u32,
    ) -> Option<WebAnimation> {
        if let WebValue::Number(n) = self.call(WebOp::Animate(frames.into(), duration_ms, 0)) {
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
fn hidden_and_reentry() {
    let mut sub = LayoutSubscription::new(5, ObservationKind::Intersection(vec![0.5]));
    let rect = |x| LayoutObservation::clipped(DomRect::new(x, 1., 4., 4.), [10., 10.]);
    sub.sample(rect(9.));
    assert!(sub.pending.take().unwrap().is_intersecting);
    sub.sample(rect(8.));
    assert_eq!(sub.pending.take().unwrap().intersection_ratio, 0.5);
    sub.no_box();
    assert_eq!(sub.pending.take().unwrap().rect, None);
    sub.no_box();
    assert!(sub.pending.is_none());
    sub.sample(rect(8.));
    assert!(sub.pending.take().unwrap().is_intersecting);
}
#[test]
fn sample_on_threshold_crossings() {
    let mut sub = LayoutSubscription::new(2, ObservationKind::Intersection(vec![0.]));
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
