use super::*;

type MutationSnapshot = std::collections::BTreeMap<u64, Vec<(u64, Vec<Option<String>>)>>;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObservationKind {
    /// Coalesced changes to direct element children in logical DOM order.
    ChildList,
    /// Observe committed element child lists and selected attributes throughout the subtree.
    Subtree {
        attribute_filter: Vec<String>,
    },
    #[doc(hidden)]
    #[serde(skip)]
    SubtreeSnapshot(Vec<String>, MutationSnapshot),
    #[doc(hidden)]
    #[serde(skip)]
    ChildSnapshot(Vec<u64>),
    Resize,
    BorderBox,
    DevicePixelContentBox,
    Intersection {
        #[serde(default)]
        root: Option<ObservationRoot>,
        thresholds: Vec<f64>,
        margin: [RootMargin; 4],
    },
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RootMargin {
    Px(f64),
    Percent(f64),
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(transparent)]
pub struct ObservationRoot(#[serde(deserialize_with = "super::transport::instance_id")] u64);
impl RootMargin {
    pub fn pixels(self, width: f64) -> f64 {
        match self {
            Self::Px(n) => n,
            Self::Percent(n) => width * (n / 100.),
        }
    }
}
impl ObservationKind {
    pub fn intersection(thresholds: Vec<f64>) -> Self {
        Self::Intersection {
            root: None,
            thresholds,
            margin: [RootMargin::Px(0.); 4],
        }
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::Subtree { attribute_filter } | Self::SubtreeSnapshot(attribute_filter, _) => {
                attribute_filter.len() <= 32
                    && attribute_filter.iter().all(|key| {
                        matches!(key.as_str(), "disabled" | "tabindex" | "role" | "id")
                            || (key.starts_with("data-") && key.len() > 5)
                    })
            }
            Self::ChildList
            | Self::ChildSnapshot(_)
            | Self::Resize
            | Self::BorderBox
            | Self::DevicePixelContentBox => true,
            Self::Intersection {
                thresholds, margin, ..
            } => {
                thresholds.len() <= 128
                    && thresholds.iter().all(|v| (0.0..=1.).contains(v))
                    && margin.iter().all(|v| {
                        let n = v.pixels(100.);
                        n.is_finite() && (-1e6..=1e6).contains(&n)
                    })
            }
        }
    }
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
    #[doc(hidden)]
    pub fn root_instance(&self) -> Option<u64> {
        match &self.kind {
            ObservationKind::Intersection { root, .. } => root.map(|r| r.0),
            _ => None,
        }
    }
    pub fn intersection_margin(&self, width: f32) -> Option<[f32; 4]> {
        match &self.kind {
            ObservationKind::ChildList
            | ObservationKind::ChildSnapshot(_)
            | ObservationKind::Subtree { .. }
            | ObservationKind::SubtreeSnapshot(..)
            | ObservationKind::Resize
            | ObservationKind::BorderBox
            | ObservationKind::DevicePixelContentBox => None,
            ObservationKind::Intersection { margin, .. } => {
                Some(margin.map(|m| m.pixels(width.into()) as f32))
            }
        }
    }
    pub fn root_bounds(&self, [w, h]: [f32; 2]) -> DomRect {
        let (w, h) = (f64::from(w), f64::from(h));
        let [top, right, bottom, left] = match &self.kind {
            ObservationKind::ChildList
            | ObservationKind::ChildSnapshot(_)
            | ObservationKind::Subtree { .. }
            | ObservationKind::SubtreeSnapshot(..)
            | ObservationKind::Resize
            | ObservationKind::BorderBox
            | ObservationKind::DevicePixelContentBox => [0.; 4],
            ObservationKind::Intersection { margin, .. } => margin.map(|m| m.pixels(w)),
        };
        DomRect::new(
            -left,
            -top,
            (w + left + right).max(0.),
            (h + top + bottom).max(0.),
        )
    }
    pub fn no_box(&mut self, time: f64, root_bounds: DomRect) {
        match self.kind {
            ObservationKind::Intersection { .. } => self.sample(LayoutObservation {
                time,
                root_bounds,
                content_rect: None,
                device_content_size: None,
                rect: None,
                intersection_rect: DomRect::new(0., 0., 0., 0.),
                intersection_ratio: 0.,
                is_intersecting: false,
            }),
            ObservationKind::ChildList
            | ObservationKind::ChildSnapshot(_)
            | ObservationKind::Subtree { .. }
            | ObservationKind::SubtreeSnapshot(..)
            | ObservationKind::Resize
            | ObservationKind::BorderBox
            | ObservationKind::DevicePixelContentBox => {
                // No initial notification for a box that has never existed.
                // Losing a previously observed box changes its size to zero.
                if self.last.is_some() {
                    let zero = DomRect::new(0., 0., 0., 0.);
                    self.sample(LayoutObservation {
                        time,
                        root_bounds,
                        content_rect: Some(zero),
                        device_content_size: Some([0; 2]),
                        rect: Some(zero),
                        intersection_rect: zero,
                        intersection_ratio: 0.,
                        is_intersecting: false,
                    });
                }
            }
        }
    }
    pub fn observes_children(&self) -> bool {
        matches!(
            self.kind,
            ObservationKind::ChildList
                | ObservationKind::ChildSnapshot(_)
                | ObservationKind::Subtree { .. }
                | ObservationKind::SubtreeSnapshot(..)
        )
    }
    pub fn subtree_filter(&self) -> Option<&[String]> {
        match &self.kind {
            ObservationKind::Subtree { attribute_filter }
            | ObservationKind::SubtreeSnapshot(attribute_filter, _) => Some(attribute_filter),
            _ => None,
        }
    }
    pub fn sample_subtree(&mut self, next: MutationSnapshot, time: f64) {
        match &mut self.kind {
            ObservationKind::SubtreeSnapshot(_, old) if *old != next => {
                *old = next;
                self.notify_mutation(time)
            }
            ObservationKind::Subtree { attribute_filter } => {
                self.kind = ObservationKind::SubtreeSnapshot(std::mem::take(attribute_filter), next)
            }
            _ => {}
        }
    }
    pub fn sample_children(&mut self, children: Vec<u64>, time: f64) {
        let ObservationKind::ChildSnapshot(old) = &mut self.kind else {
            self.kind = ObservationKind::ChildSnapshot(children);
            return;
        };
        if *old != children {
            *old = children;
            self.notify_mutation(time);
        }
    }
    fn notify_mutation(&mut self, time: f64) {
        let mut change = LayoutObservation::clipped(DomRect::new(0., 0., 0., 0.), [0., 0.]);
        change.time = time;
        change.rect = None;
        self.pending = Some(change);
    }
    pub fn sample(&mut self, next: LayoutObservation) {
        let changed = self.last.is_none_or(|prev| match &self.kind {
            ObservationKind::ChildList
            | ObservationKind::ChildSnapshot(_)
            | ObservationKind::Subtree { .. }
            | ObservationKind::SubtreeSnapshot(..) => false,
            ObservationKind::Resize => {
                let size =
                    |r: LayoutObservation| r.content_rect.or(r.rect).map(|b| (b.width, b.height));
                size(prev) != size(next)
            }
            ObservationKind::DevicePixelContentBox => {
                prev.device_content_size != next.device_content_size
            }
            ObservationKind::BorderBox => {
                prev.rect.map(|r| (r.width, r.height)) != next.rect.map(|r| (r.width, r.height))
            }
            ObservationKind::Intersection { thresholds, .. } => {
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
            Some(*v)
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
/// A single property track, with equally spaced, linear keyframes.
#[derive(Debug)]
pub enum AnimationFrames {
    Opacity(Vec<OpacityKeyframe>),
    /// CSS transform: rotate(angle), in degrees. Replaces the transform list.
    RotateDegrees(Vec<f32>),
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum AnimationFill {
    #[default]
    None,
    Forwards,
}
#[derive(Debug, Default, Clone, Copy)]
pub struct AnimationOptions {
    pub duration_ms: u32,
    pub fill: AnimationFill,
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
    Finished,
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
        match self.target.call(WebOp::AnimationState(self.id)) {
            WebValue::Text(state) => match state.as_str() {
                "finished" => Some(PlaybackState::Finished),
                "paused" => Some(PlaybackState::Paused),
                "running" => Some(PlaybackState::Running),
                _ => None,
            },
            _ => None,
        }
    }
    /// Hold the clock at its end. Only forwards fill keeps the final style.
    pub fn finish(&self) -> bool {
        self.target.test(WebOp::FinishAnimation(self.id))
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
    pub fn observe_intersection(
        &self,
        root: Option<&Self>,
        thresholds: Vec<f64>,
        margin: [RootMargin; 4],
    ) -> Option<LayoutObserver> {
        if root.is_some_and(|r| !Arc::ptr_eq(&r.host.0, &self.host.0)) {
            return None;
        }
        self.observe(ObservationKind::Intersection {
            root: root.map(|r| ObservationRoot(r.instance)),
            thresholds,
            margin,
        })
    }
    pub fn observe(&self, kind: ObservationKind) -> Option<LayoutObserver> {
        if !kind.valid() {
            return None;
        }
        let kind = if let ObservationKind::Subtree { attribute_filter } = kind {
            let mut snapshot = MutationSnapshot::new();
            let mut stack = vec![self.clone()];
            while let Some(node) = stack.pop() {
                let attrs = attribute_filter
                    .iter()
                    .map(|name| node.get_attribute(name))
                    .collect();
                let children = node.host.find(node.instance, WebOp::Children).ok()?;
                let mut row = vec![(node.instance, attrs)];
                row.extend(children.iter().map(|c| (c.instance, Vec::new())));
                snapshot.insert(node.instance, row);
                stack.extend(children);
            }
            ObservationKind::SubtreeSnapshot(attribute_filter, snapshot)
        } else if matches!(kind, ObservationKind::ChildList) {
            let initial = self.host.find(self.instance, WebOp::Children).ok()?;
            ObservationKind::ChildSnapshot(initial.into_iter().map(|e| e.instance).collect())
        } else {
            kind
        };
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
        self.start_animation(WebOp::Animate(frames.into(), duration_ms, 0))
    }
    /// Play 2–128 finite values. Dropping or cancelling the handle restores the base style.
    pub fn animate_with_options(
        &self,
        frames: AnimationFrames,
        options: AnimationOptions,
    ) -> Option<WebAnimation> {
        self.start_animation(WebOp::AnimateWithOptions(frames, options))
    }
    fn start_animation(&self, op: WebOp) -> Option<WebAnimation> {
        if let WebValue::Number(n) = self.call(op) {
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
    let mut sub = LayoutSubscription::new(5, ObservationKind::intersection(vec![0.5]));
    let rect = |x| LayoutObservation::clipped(DomRect::new(x, 1., 4., 4.), [10., 10.]);
    sub.sample(rect(9.));
    assert!(sub.pending.take().unwrap().is_intersecting);
    sub.sample(rect(8.));
    assert_eq!(sub.pending.take().unwrap().intersection_ratio, 0.5);
    sub.no_box(0., DomRect::new(0., 0., 10., 10.));
    assert_eq!(sub.pending.take().unwrap().rect, None);
    sub.no_box(0., DomRect::new(0., 0., 10., 10.));
    assert!(sub.pending.is_none());
    sub.sample(rect(8.));
    assert!(sub.pending.take().unwrap().is_intersecting);
}
#[test]
fn resize_reports_loss_of_box_once_and_repeats_on_restore() {
    let mut sub = LayoutSubscription::new(1, ObservationKind::Resize);
    let root = DomRect::new(0., 0., 20., 20.);
    sub.no_box(0., root);
    assert!(sub.pending.is_none());
    sub.sample(LayoutObservation::clipped(root, [20., 20.]));
    assert!(sub.pending.take().is_some());
    sub.no_box(1., root);
    let zero = sub.pending.take().unwrap().rect.unwrap();
    assert_eq!((zero.width, zero.height), (0., 0.));
    sub.no_box(2., root);
    assert!(sub.pending.is_none());
    sub.sample(LayoutObservation::clipped(root, [20., 20.]));
    assert!(sub.pending.take().is_some());
}

#[test]
fn sample_on_threshold_crossings() {
    let mut sub = LayoutSubscription::new(2, ObservationKind::intersection(vec![0.]));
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
