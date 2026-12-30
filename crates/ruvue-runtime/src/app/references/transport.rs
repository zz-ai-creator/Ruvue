//! Synchronous worker-to-UI calls. Neither thread holds a host lock while
//! waiting for the other. Only the UI side touches Live, Router and Scene.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};
pub(super) fn instance_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    String::deserialize(d)?
        .parse()
        .map_err(serde::de::Error::custom)
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
#[doc(hidden)]
pub enum WebOp {
    Subscribe(String, bool, bool, u64),
    SubscribeScript(String, bool, bool, u64, bool),
    SubscribeEnvironment(String, bool, bool, u64, bool, bool),
    Disconnected(Vec<String>),
    ById(String),
    First(String),
    All(String),
    Active,
    Parent,
    EventPath(bool, String, String),
    FormActivation,
    FormFinish(String),
    FormReport(String),
    ChoiceBegin,
    ChoiceFinish(bool),
    ChoiceState,
    ScriptPhase(String, bool),
    EnvironmentPhase(String, bool, bool),
    TemplateClaim(String, String, [bool; 4], crate::events::ScriptGuards),
    Closest(String),
    Matches(String),
    Connected,
    CanUse,
    Rect,
    SelectedOverlayCandidate,
    OverlayGeometry,
    SetPointerCapture(i32),
    ReleasePointerCapture(i32),
    HasPointerCapture(i32),
    ClientWidth,
    ClientHeight,
    OffsetWidth,
    OffsetHeight,
    Observe(ObservationKind, u64),
    Unobserve(u32),
    ReadObservation(u32),
    Animate(Vec<OpacityKeyframe>, u32, u64),
    #[serde(skip_deserializing)]
    AnimateWithOptions(AnimationFrames, AnimationOptions),
    FinishAnimation(u32),
    AnimationState(u32),
    AnimationTime(u32),
    AnimationPaused(u32),
    ReleaseAnimations(u64),
    PauseAnimation(u32, bool),
    CancelAnimation(u32),
    Context(Option<Paint>),
    #[serde(skip)]
    ContextBatch(CanvasBatch),
    LineCap,
    SetLineCap(LineCap),
    LineJoin,
    SetLineJoin(LineJoin),
    GlobalCompositeOperation,
    SetGlobalCompositeOperation(CompositeOperation),
    ImageSmoothingEnabled,
    SetImageSmoothingEnabled(bool),
    MiterLimit,
    SetMiterLimit(f32),
    ShadowBlur,
    SetShadowBlur(f32),
    ShadowOffsetX,
    SetShadowOffsetX(f32),
    ShadowOffsetY,
    SetShadowOffsetY(f32),
    ShadowColor,
    SetShadowColor([u8; 4]),
    TextAlign,
    SetTextAlign(TextAlign),
    TextBaseline,
    SetTextBaseline(TextBaseline),
    Font,
    SetFont(String),
    CreateGradient(GradientShape),
    ColorStop(u32, f32, [u8; 4]),
    SetGradient(u32, bool),
    ExportCanvas(ImageFormat, Option<f32>, bool),
    NewPath,
    PathCommand(u32, Paint),
    DropPath(u32),
    PaintPath(u32, Paint),
    GetTransform,
    MeasureText(String),
    IsPointInPath([f32; 2], bool),
    IsPointInStroke([f32; 2]),
    GetLineDash,
    LineDashOffset,
    SetLineDashOffset(f32),
    #[serde(skip)]
    GetImageData([i32; 2], [u32; 2]),
    #[serde(skip)]
    PutImageData(ImageData, [i32; 2]),
    DrawImage(
        #[serde(deserialize_with = "instance_id")] u64,
        Option<[f32; 4]>,
        [f32; 2],
        Option<[f32; 2]>,
    ),
    FillStyle,
    StrokeStyle,
    LineWidth,
    GlobalAlpha,
    Checked,
    Indeterminate,
    Required,
    Drain(u64),
    RequestFrame(u64),
    CancelFrame(u32),
    TakeFrame(u32),
    Media(String),
    Children,
    ChildCount,
    ChildAt(usize),
    NamedItem(String),
    LastChild,
    Previous,
    Next,
    Contains(#[serde(deserialize_with = "instance_id")] u64),
    LocalName,
    TextContent,
    Attribute(String),
    Value,
    TextLength,
    Disabled,
    Placeholder,
    Direction,
    Width,
    Height,
    Classes,
    Style,
    #[serde(skip)]
    Click,
    Dispatch(String, String, bool, bool, bool),
    Focus,
    Blur,
    #[serde(skip)]
    SetAriaValueNow(Option<String>),
    #[serde(skip)]
    SetValue(String),
    ScrollTo(ScrollOptions),
    ScrollBy(ScrollOptions),
    ScrollIntoView(ScrollIntoViewOptions),
    ScrollTop,
    ScrollWidth,
    ScrollHeight,
    ScrollLeft,
    Selection,
    SetSelectionRange(usize, usize, SelectionDirection),
    SelectedText,
    Select,
    ReadOnly,
    InsertText(String),
    Undo,
}
type WebBatch = (Vec<(u32, f64)>, Vec<(u32, Option<LayoutObservation>)>);

#[derive(Serialize, Debug)]
#[serde(untagged)]
#[doc(hidden)]
pub enum WebValue {
    Batch(WebBatch),
    Nodes(Vec<u64>),
    EventPath(Vec<String>, Vec<(usize, bool, u8)>, bool, bool),
    TemplateCall(String, String, [bool; 5], Option<String>),
    Bool(bool),
    Classes(Vec<String>),
    Rect(DomRect),
    Overlay(OverlaySelection),
    Geometry(OverlayGeometry),
    Style(StyleSnapshot),
    Layout(Box<LayoutObservation>),
    Selection([usize; 2]),
    Direction(SelectionDirection),
    Matrix([f32; 6]),
    Metrics(TextMetrics),
    Align(TextAlign),
    Baseline(TextBaseline),
    Gradient(u32),
    Blob(CanvasBlob),
    #[serde(skip)]
    Pixels(ImageData),
    LineCap(LineCap),
    LineJoin(LineJoin),
    CompositeOperation(CompositeOperation),
    ShadowColor([u8; 4]),
    Dash(Vec<f32>),
    Text(String),
    Number(f64),
    InvalidSelector,
    Missing,
    Failure(WebError),
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WebError {
    CallbackException,
    QueueFull,
    Expired,
    Disconnected,
    UnsupportedEvent,
    ListenerLimit,
    UnsupportedMedia,
    FrameLimit,
    ResourceLimit,
}
pub(crate) struct Call {
    target: u64,
    op: WebOp,
    reply: SyncSender<WebValue>,
    claimed: Arc<AtomicBool>,
    deadline: Instant,
}
impl Host {
    // A projection receipt is awaited on the UI thread. Never synchronously
    // enqueue work back to that blocked thread, including from cleanup hooks.
    pub(crate) fn suspend_requests(&self) -> impl Drop + use<> {
        struct Restore(Host, bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                self.0.0.lock().unwrap().web_paused = self.1;
            }
        }
        let previous = std::mem::replace(&mut self.0.lock().unwrap().web_paused, true);
        Restore(self.clone(), previous)
    }
    pub(crate) fn serving_request(&self) -> bool {
        self.0.lock().unwrap().serving_request
    }
    fn enter_request(&self) -> impl Drop + use<> {
        struct Restore(Host, bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                self.0.0.lock().unwrap().serving_request = self.1;
            }
        }
        let prior = std::mem::replace(&mut self.0.lock().unwrap().serving_request, true);
        Restore(self.clone(), prior)
    }
    // Only retire calls not yet handed to dispatch. A claimed call retains
    // its reply channel and must report its actual outcome.
    #[doc(hidden)]
    pub fn close_preview(&self) {
        let calls = {
            let mut state = self.0.lock().unwrap();
            state.view = None;
            state.wake = None;
            std::mem::take(&mut state.calls)
        };
        for call in calls {
            let _ = call.reply.send(WebValue::Failure(WebError::Disconnected));
        }
    }
    pub(crate) fn same_document(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn invoke(&self, target: u64, op: WebOp) -> WebValue {
        if let WebOp::Media(ref query) = op {
            let Some(view) = self.viewport() else {
                return WebValue::Missing;
            };
            if let Some(value) = evaluate_media(query, view.logical, view.dark, view.reduced_motion)
            {
                return WebValue::Bool(value);
            }
            self.0.lock().unwrap().web_error = Some(WebError::UnsupportedMedia);
            return WebValue::Missing;
        }
        if matches!(
            op,
            WebOp::ReleaseAnimations(_) | WebOp::Unobserve(_) | WebOp::DropPath(_)
        ) {
            self.release(target, op);
            return WebValue::Bool(true);
        }
        let result = crate::worker::listener_query(self, target, op).unwrap_or_else(|op| {
            self.invoke_until(target, op, Instant::now() + Duration::from_secs(1))
        });
        if let WebValue::Failure(error) = result {
            self.0.lock().unwrap().web_error = Some(error);
        }
        result
    }
    /// Consume the latest transport or registration failure for this window.
    pub fn take_web_error(&self) -> Option<WebError> {
        self.0.lock().unwrap().web_error.take()
    }
    fn invoke_until(&self, target: u64, op: WebOp, deadline: Instant) -> WebValue {
        let claimed = Arc::new(AtomicBool::new(false));
        let (tx, rx) = sync_channel(1);
        let wake = {
            let mut state = self.0.lock().unwrap();
            if state.view.is_none() {
                return WebValue::Missing;
            }
            if state.web_paused {
                return WebValue::Failure(WebError::Disconnected);
            }
            if state.calls.len() >= 256 {
                return WebValue::Failure(WebError::QueueFull);
            }
            state.calls.push_back(Call {
                target,
                op,
                reply: tx,
                claimed: claimed.clone(),
                deadline,
            });
            state.wake.clone()
        };
        if let Some(notify) = wake {
            notify()
        }
        // Exactly one side can claim the call. After UI acceptance a timeout
        // cannot be reported as cancellation of a mutation already in flight.
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(value) => value,
            Err(_) if !claimed.swap(true, Ordering::AcqRel) => WebValue::Failure(WebError::Expired),
            Err(_) => rx
                .recv()
                .unwrap_or(WebValue::Failure(WebError::Disconnected)),
        }
    }
    #[doc(hidden)]
    pub fn wake_ui(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.0.lock().unwrap().wake = Some(Arc::new(wake))
    }
    #[doc(hidden)]
    pub(crate) fn release(&self, target: u64, op: WebOp) {
        let wake = {
            let mut s = self.0.lock().unwrap();
            s.releases.push((target, op));
            s.wake.clone()
        };
        if let Some(wake) = wake {
            wake()
        }
    }
    #[doc(hidden)]
    pub fn service_web(&self, mut dispatch: impl FnMut(u64, WebOp) -> WebValue) -> bool {
        let (batch, releases) = {
            let mut s = self.0.lock().unwrap();
            (
                std::mem::take(&mut s.calls),
                std::mem::take(&mut s.releases),
            )
        };
        let serviced = !batch.is_empty() || !releases.is_empty();
        for (target, op) in releases {
            dispatch(target, op);
        }
        for call in batch {
            let state = self.0.lock().unwrap();
            if state.view.is_none() {
                drop(state);
                let _ = call.reply.send(WebValue::Failure(WebError::Disconnected));
                continue;
            }
            let accepted =
                Instant::now() < call.deadline && !call.claimed.swap(true, Ordering::AcqRel);
            drop(state);
            if accepted {
                let _request = self.enter_request();
                let result = dispatch(call.target, call.op);
                let _ = call.reply.send(result);
            } else {
                let _ = call.reply.send(WebValue::Failure(WebError::Expired));
            }
        }
        serviced
    }
    pub(crate) fn script_web(&self, token: &str, raw: &str) -> crate::Result<serde_json::Value> {
        let target = token
            .parse()
            .map_err(|_| crate::Error::Type("Invalid element token".into()))?;
        let op = serde_json::from_str(raw).map_err(|e| crate::Error::Type(e.to_string()))?;
        // Script cancellation has no return value. It must survive a saturated call queue.
        if matches!(op, WebOp::CancelFrame(_)) {
            self.release(0, op);
            return Ok(serde_json::Value::Null);
        }
        Ok(match self.invoke(target, op) {
            WebValue::Nodes(ids) => {
                serde_json::json!(ids.into_iter().map(|id| id.to_string()).collect::<Vec<_>>())
            }
            WebValue::InvalidSelector => {
                serde_json::json!({"error":"RUVUE-DOM-0012 UnsupportedSelector"})
            }
            WebValue::Failure(_) => serde_json::Value::Null,
            v => serde_json::json!(v),
        })
    }
}

impl WebValue {
    /// Snapshot the logical path once. Scripts keep the event and detail in their VM.
    pub fn event_path(path: Vec<u64>, bubbles: bool, event_type: &str, interface: &str) -> Self {
        let count = ruvue_web::events::environment_len(true, event_type);
        // Keep non-element references out of the decimal instance ID list.
        let steps = ruvue_web::events::script_steps(path.len() + count, bubbles);
        Self::EventPath(
            path.into_iter().map(|k| k.to_string()).collect(),
            steps,
            count == 2,
            crate::events::activates_on_dispatch(event_type, interface),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expired_work_cannot_mutate_and_unsubscribe_bypasses_full_queue() {
        let h = Host::default();
        h.present(Viewport::default());
        let guard = h.registration(1, 9, crate::events::Kind::Click, false, false);
        for _ in 0..256 {
            assert!(matches!(
                h.invoke_until(9, WebOp::Undo, Instant::now()),
                WebValue::Failure(WebError::Expired)
            ));
        }
        assert!(!h.node(9).undo());
        assert_eq!(h.take_web_error(), Some(WebError::QueueFull));
        assert!(h.script_web("9", r#""undo""#).unwrap().is_null());
        assert_eq!(h.take_web_error(), Some(WebError::QueueFull));
        assert!(h.unsubscribe(1));
        assert!(!guard.active());
        assert!(
            h.script_web("0", r#"{"cancelFrame":27}"#)
                .unwrap()
                .is_null()
        );
        let mut cancelled = false;
        h.service_web(|target, op| {
            assert!(matches!((target, op), (0, WebOp::CancelFrame(27))));
            cancelled = true;
            WebValue::Bool(true)
        });
        assert!(cancelled);
        assert_eq!(h.take_web_error(), None);
    }
    #[test]
    fn projection_cleanup_rejects_sync_calls_without_blocking_releases() {
        let host = Host::default();
        host.present(Viewport::default());
        {
            let _paused = host.suspend_requests();
            for _ in 0..3 {
                assert!(matches!(
                    host.invoke(5, WebOp::Undo),
                    WebValue::Failure(WebError::Disconnected)
                ));
            }
            host.release(0, WebOp::CancelFrame(9));
        }
        assert!(host.service_web(|_, op| {
            assert!(matches!(op, WebOp::CancelFrame(9)));
            WebValue::Missing
        }));
        assert!(!host.0.lock().unwrap().web_paused);
    }
    #[test]
    fn closing_preview_completes_unclaimed_calls_and_stops_admission() {
        let host = Host::default();
        host.present(Viewport::default());
        let (tx, rx) = std::sync::mpsc::channel();
        host.wake_ui(move || tx.send(()).unwrap());
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                host.invoke_until(5, WebOp::Undo, Instant::now() + Duration::from_secs(10))
            });
            rx.recv_timeout(Duration::from_secs(1)).unwrap();
            host.close_preview();
            assert!(matches!(
                waiting.join().unwrap(),
                WebValue::Failure(WebError::Disconnected)
            ));
            assert!(matches!(host.invoke(5, WebOp::Undo), WebValue::Missing));
            assert!(!host.service_web(|_, _| panic!("cancelled mutation")));
        });
    }
    #[test]
    fn accepted_operation_cannot_report_a_false_timeout() {
        let host = Host::default();
        host.present(Viewport::default());
        let (wake, ready) = std::sync::mpsc::channel();
        host.wake_ui(move || wake.send(()).unwrap());
        let deadline = Instant::now() + Duration::from_millis(150);
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| host.invoke_until(5, WebOp::Undo, deadline));
            ready.recv_timeout(Duration::from_secs(1)).unwrap();
            let second = scope.spawn(|| {
                host.invoke_until(6, WebOp::Undo, Instant::now() + Duration::from_secs(5))
            });
            ready.recv_timeout(Duration::from_secs(1)).unwrap();
            host.service_web(|id, _| {
                assert_eq!(id, 5);
                host.close_preview();
                std::thread::sleep(
                    deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(10),
                );
                WebValue::Bool(true)
            });
            assert!(matches!(worker.join().unwrap(), WebValue::Bool(true)));
            assert!(matches!(
                second.join().unwrap(),
                WebValue::Failure(WebError::Disconnected)
            ));
        });
    }
}
