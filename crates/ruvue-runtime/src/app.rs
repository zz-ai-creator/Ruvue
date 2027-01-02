//! Window-local command port. Scene handles stay on the UI thread.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

pub const PLATFORM: &str = std::env::consts::OS;
pub const ARCH: &str = std::env::consts::ARCH;
pub const FAMILY: &str = std::env::consts::FAMILY;
pub const DEBUG: bool = cfg!(debug_assertions);

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[doc(hidden)]
pub enum WindowCommand {
    Title(String),
    Minimize(bool),
    Maximize(bool),
    Visible(bool),
    Focus,
    Close,
    Fullscreen(bool),
    Decorations(bool),
    Resizable(bool),
    FrameLimits([Option<[u32; 2]>; 2]),
    Topmost(bool),
    SkipTaskbar(bool),
    Icon(Vec<u8>),
    Resize([u32; 2]),
    Limits(Option<[u32; 2]>, Option<[u32; 2]>),
    Monitor(usize, [i32; 2]),
    Frame(Option<[i32; 2]>, Option<[u32; 2]>),
    Drag,
    Redraw,
    UpdateInterval(u32),
}
impl WindowCommand {
    fn valid(&self) -> bool {
        match self {
            Self::Title(t) => {
                t.len() <= browser::BrowserWindow::MAX_TITLE_BYTES && !t.contains('\0')
            }
            Self::Resize(size) => !size.contains(&0),
            Self::Limits(min, max) => {
                min.iter().chain(max).all(|s| !s.contains(&0))
                    && min
                        .zip(*max)
                        .is_none_or(|(a, b)| a[0] <= b[0] && a[1] <= b[1])
            }
            _ => true,
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[doc(hidden)]
pub enum NativeOp {
    Listen(Listener),
    Canvas(Vec<Paint>),
    Drawing(Vec<Draw>),
    Motion(Motion),
    Collection(Collection),
    Profile(bool),
    Report,
    NextFrame,
    Measure(Option<f32>),
    Announce(String, bool),
    Cut,
    Copy,
    Paste,
    Pick([f32; 2]),
}
#[derive(Default, Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub logical: [f32; 2],
    pub physical: [u32; 2],
    /// Physical client pixels per logical layout unit at presentation.
    pub scale: f32,
    pub dark: bool,
    pub reduced_motion: bool,
    pub mounted: usize,
}
impl Viewport {
    fn convert(&self, p: [f32; 2], map: impl Fn(f32) -> f32) -> Option<[f32; 2]> {
        if self.physical.contains(&0)
            || !self.scale.is_finite()
            || self.scale <= 0.
            || self.logical.iter().any(|v| !v.is_finite() || *v <= 0.)
        {
            return None;
        }
        let point = p.map(map);
        point.iter().all(|v| v.is_finite()).then_some(point)
    }
    /// Preserve subpixel positions. Rounding belongs to the raster boundary.
    pub fn physical_point(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        self.convert(p, |v| v * self.scale)
    }
    pub fn logical_point(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        self.convert(p, |v| v / self.scale)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pick {
    pub point: [f32; 2],
    pub shape: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Clipboard {
    Read,
    Write(String),
}
mod file_clipboard;
pub use file_clipboard::*;
mod collections;
pub use collections::*;
pub(crate) mod signal;
pub use signal::{Signal, batch};
mod windows;
pub use windows::*;
mod tools;
pub use tools::*;
pub(crate) mod references;
pub use references::{
    AnimationFill, AnimationFrameId, AnimationFrames, AnimationOptions, CanvasBatch, CanvasBlob,
    CanvasGradient, CanvasRenderingContext2D, CanvasStyle, Changes, CompositeOperation,
    CssStyleDeclaration, DomMatrix, DomPoint, DomRect, DomTokenList, EventNotice, FillRule,
    GradientShape, HtmlCollection, ImageData, ImageFormat, LayoutObservation, LayoutObserver,
    LayoutSubscription, LineCap, LineJoin, ListenerDocument, MediaQueryList, NoticeData,
    ObservationKind, ObservationRoot, OpacityKeyframe, OverlayGeometry, OverlaySelection, Path2D,
    PerformanceEntry, PerformanceObserver, PlaybackState, Registration, Reply, RootMargin,
    ScrollAlignment, ScrollBehavior, ScrollIntoViewOptions, ScrollOptions, SelectionDirection,
    Selector, StyleSnapshot, Subscription, TextAlign, TextBaseline, TextMetrics, Tree,
    UnsupportedSelector, WebAnimation, WebEnvironment, WebError, WebOp, WebValue, evaluate_media,
    parse_canvas_font,
};
use references::{Call, PerformanceQueue, TimeOrigin};
pub(crate) mod browser;

/// Window readiness bits shared with the generated worker binding.
#[doc(hidden)]
pub use ruvue_view::web::WebChanges;
#[derive(Default)]
struct State {
    web_ready: u8,
    web_paused: bool,
    serving_request: bool,
    origin: TimeOrigin,
    performance: VecDeque<PerformanceEntry>,
    performance_observers: BTreeMap<u64, PerformanceQueue>,
    desktop: Option<DesktopPort>,
    fullscreen_root: Option<u64>,
    fullscreen_events: VecDeque<crate::events::Kind>,
    calls: VecDeque<Call>,
    releases: Vec<(u64, WebOp)>,
    web_error: Option<WebError>,
    notices: VecDeque<EventNotice>,
    active_subscriptions: std::collections::BTreeSet<u64>,
    document_actions_dirty: bool,
    document_actions: BTreeMap<u64, DocumentAction>,
    subscription: u64,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    next: u64,
    results: BTreeMap<u64, Reply>,
    files: file_clipboard::Slot,
    clipboard: Option<Clipboard>,
    clipboard_id: u64,
    clipboard_owner: Option<u64>,
    processing: bool,
    reply: Option<Result<Option<String>, String>>,
    view: Option<Viewport>,
    native: VecDeque<(u64, NativeOp, u64)>,
    window: Option<Arc<dyn Fn(WindowCommand) -> bool + Send + Sync>>,
    // Last field: the close receipt covers destructors of retained callbacks.
    _run: crate::teardown::Ticket,
}
/// Last presented data and bounded requests for one application window.
/// Obtain this port from [crate::tasks::Tasks::host].
#[derive(Default, Clone)]
pub struct Host(Arc<Mutex<State>>);

#[derive(Clone)]
pub(crate) struct DocumentAction {
    pub owner: Arc<(String, String)>,
    pub action: &'static str,
    pub kind: crate::events::Kind,
    pub capture: bool,
    pub passive: bool,
}
impl Host {
    pub(crate) fn register_document_action(&self, entry: DocumentAction) -> u64 {
        let id = self.next_subscription();
        let mut s = self.0.lock().unwrap();
        s.document_actions.insert(id, entry);
        s.document_actions_dirty = true;
        id
    }
    pub(crate) fn remove_document_action(&self, id: u64) {
        let mut s = self.0.lock().unwrap();
        s.document_actions.remove(&id);
        s.document_actions_dirty = true;
    }
    pub(crate) fn document_action(&self, id: u64) -> Option<DocumentAction> {
        self.0.lock().unwrap().document_actions.get(&id).cloned()
    }
    #[doc(hidden)]
    pub fn take_document_listener_change(&self) -> bool {
        std::mem::take(&mut self.0.lock().unwrap().document_actions_dirty)
    }
    #[doc(hidden)]
    /// Ordered by registration ID for linear reconciliation in the host.
    pub fn document_listeners(&self) -> Vec<(u64, crate::events::Kind, bool, bool)> {
        self.0
            .lock()
            .unwrap()
            .document_actions
            .iter()
            .map(|(&id, a)| (id, a.kind, a.capture, a.passive))
            .collect()
    }
}
impl Host {
    #[doc(hidden)]
    pub fn connect(&self, send: impl Fn(WindowCommand) -> bool + Send + Sync + 'static) {
        self.0.lock().unwrap().window = Some(Arc::new(send));
    }
    pub fn read_text(&self) -> Option<u64> {
        self.queue_text(Clipboard::Read)
    }
    pub fn write_text(&self, text: String) -> Option<u64> {
        self.queue_text(Clipboard::Write(text))
    }
    fn queue_text(&self, op: Clipboard) -> Option<u64> {
        let mut s = self.0.lock().unwrap();
        if s.processing
            || s.files.busy()
            || s.clipboard.is_some()
            || s.reply.is_some()
            || matches!(&op,Clipboard::Write(t) if t.len()>1048576)
            || !s
                .window
                .as_ref()
                .is_some_and(|send| send(WindowCommand::Redraw))
        {
            return None;
        }
        s.clipboard_id += 1;
        s.clipboard_owner = Some(s.clipboard_id);
        s.clipboard = Some(op);
        Some(s.clipboard_id)
    }
    pub fn take_text_result(&self, id: u64) -> Option<Result<Option<String>, String>> {
        let mut s = self.0.lock().unwrap();
        if s.clipboard_owner != Some(id) {
            return None;
        }
        let reply = s.reply.take()?;
        s.clipboard_owner = None;
        Some(reply)
    }
    pub fn cancel_text_request(&self, id: u64) {
        let mut s = self.0.lock().unwrap();
        if s.clipboard_owner == Some(id) {
            s.clipboard_owner = None;
            s.clipboard = None;
            s.reply = None;
        }
    }
    #[doc(hidden)]
    pub fn service_clipboard(&self, run: impl FnOnce(Clipboard) -> Result<Option<String>, String>) {
        let mut s = self.0.lock().unwrap();
        if let Some(op) = s.clipboard.take() {
            s.processing = true;
            drop(s);
            let reply = run(op);
            let mut s = self.0.lock().unwrap();
            s.processing = false;
            if s.clipboard_owner.is_some() {
                s.reply = Some(reply);
                s.web_ready |= WebChanges::CLIPBOARD;
            }
        }
    }
    fn submit_window(&self, op: WindowCommand) -> bool {
        if !op.valid() {
            return false;
        }
        let requested = match &op {
            WindowCommand::Fullscreen(on) => Some(*on),
            _ => None,
        };
        let send = self.0.lock().unwrap().window.clone();
        let sent = send.is_some_and(|send| send(op));
        if let Some(on) = requested {
            self.confirm_fullscreen(sent, on);
        }
        sent
    }
    pub fn viewport(&self) -> Option<Viewport> {
        self.0.lock().unwrap().view.clone()
    }
    fn submit_native(&self, instance: u64, op: NativeOp) -> Option<u64> {
        if match &op {
            NativeOp::Collection(cmd) => !cmd.valid(),
            NativeOp::Listen(l) => !l.valid(),
            NativeOp::Canvas(c) => !valid_canvas(c),
            NativeOp::Drawing(d) => !valid_drawing(d),
            NativeOp::Motion(m) => !m.valid(),
            NativeOp::Pick(p) => !p.iter().all(|x| x.is_finite()),
            NativeOp::Announce(s, _) => s.is_empty() || s.len() > 65536,
            NativeOp::Measure(w) => w.is_some_and(|x| !x.is_finite() || x < 0.),
            _ => false,
        } {
            return None;
        }
        if !matches!(self.invoke(instance, WebOp::CanUse), WebValue::Bool(true)) {
            return None;
        }
        let mut s = self.0.lock().unwrap();
        if s.native.len() >= 256 {
            return None;
        }
        if let Some(send) = &s.window
            && !send(WindowCommand::Redraw)
        {
            return None;
        }
        s.next += 1;
        let ticket = s.next;
        s.native.push_back((instance, op, ticket));
        Some(ticket)
    }
    #[doc(hidden)]
    pub fn present(&self, view: Viewport) {
        let mut state = self.0.lock().unwrap();
        if state.view.as_ref().is_none_or(|v| {
            v.logical != view.logical
                || v.physical != view.physical
                || v.dark != view.dark
                || v.reduced_motion != view.reduced_motion
        }) {
            state.web_ready |= WebChanges::VIEWPORT;
        }
        state.view = Some(view);
    }
    #[doc(hidden)]
    pub fn mark_web_ready(&self, sources: u8) {
        self.0.lock().unwrap().web_ready |= sources;
    }
    #[doc(hidden)]
    pub fn pending_web_sources(&self) -> u8 {
        self.0.lock().unwrap().web_ready
    }
    #[doc(hidden)]
    pub fn take_web_ready(&self) -> u8 {
        std::mem::take(&mut self.0.lock().unwrap().web_ready)
    }
    #[doc(hidden)]
    pub fn drain_native(&self) -> VecDeque<(u64, NativeOp, u64)> {
        std::mem::take(&mut self.0.lock().unwrap().native)
    }
}
/// Convert a UTF-16 code-unit index, rejecting a split surrogate.
pub fn byte_offset(text: &str, index: usize) -> Option<usize> {
    let mut left = index;
    for (byte, ch) in text.char_indices() {
        if left == 0 {
            return Some(byte);
        }
        left = left.checked_sub(ch.len_utf16())?;
    }
    (left == 0).then_some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_and_unicode() {
        assert_eq!(byte_offset("A🙂B", 1), Some(1));
        assert_eq!(byte_offset("A🙂B", 2), None);
        assert_eq!(byte_offset("A🙂B", 3), Some(5));
        assert_eq!(byte_offset("A🙂B", 5), None);
        let v = Viewport {
            logical: [80., 40.],
            physical: [160, 80],
            scale: 2.,
            ..Default::default()
        };
        assert_eq!(v.logical_point([10., 20.]), Some([5., 10.]));
        let fractional = Viewport {
            physical: [125, 103],
            logical: [100., 82.4],
            scale: 1.25,
            ..v
        };
        assert_eq!(fractional.physical_point([-2., 0.5]), Some([-2.5, 0.625]));
        assert_eq!(fractional.logical_point([-2.5, 0.625]), Some([-2., 0.5]));
        assert_eq!(fractional.physical_point([f32::MAX, 1.]), None);
        assert_eq!(fractional.logical_point([f32::NAN, 1.]), None);
    }
    #[test]
    fn desktop_requests_and_stale_ids() {
        let h = Host::default();
        assert!(!h.submit_window(WindowCommand::Close));
        assert!(!h.read_text().is_some());
        h.connect(|op| !matches!(op, WindowCommand::Close));
        assert!(h.submit_window(WindowCommand::Redraw));
        assert!(!h.submit_window(WindowCommand::Close));
        let lease = WindowLease::root(Some(Default::default()));
        lease.bind(&h);
        lease.ready(|_| true);
        let win = h.browser_window().unwrap();
        win.set_title("Demo".into()).unwrap();
        assert!(win.set_title("bad\0title".into()).is_err());
        assert!(win.set_title("x".repeat(16385)).is_err());
        assert!(!h.submit_window(WindowCommand::Resize([0, 50])));
        assert!(!h.submit_window(WindowCommand::Limits(Some([50, 30]), Some([10, 60]))));
        let id = h.read_text().unwrap();
        assert!(!h.read_text().is_some());
        h.service_clipboard(|_| Ok(Some("hello".into())));
        assert_eq!(h.take_text_result(id), Some(Ok(Some("hello".into()))));
        assert!(h.take_text_result(id).is_none());
        let pick = Reply::Pick(Pick {
            point: [2., 3.],
            shape: Some("1".into()),
        });
        h.finish(10, pick.clone());
        assert_eq!(h.take_result(10), Some(pick));
        assert!(h.take_result(10).is_none());
    }
}
