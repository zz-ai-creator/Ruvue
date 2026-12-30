use super::*;
mod dom;
pub use dom::*;
mod performance;
pub use performance::*;
mod environment;
pub use environment::*;
mod listener_document;
mod listeners;
pub use listener_document::ListenerDocument;
#[cfg(test)]
mod tests;
pub use listeners::*;
mod canvas;
pub use canvas::*;
mod canvas_batch;
pub use canvas_batch::CanvasBatch;
use canvas_batch::decode_paint;
mod effects;
mod observation;
pub use effects::*;
mod transport;
pub use observation::{
    LayoutObservation, OverlayGeometry, OverlaySelection, ScrollAlignment, ScrollBehavior,
    ScrollIntoViewOptions, ScrollOptions, StyleSnapshot,
};
pub use ruvue_web::{DomMatrix, DomPoint, DomRect, Selector, Tree, UnsupportedSelector};
pub(super) use transport::Call;
pub use transport::{WebError, WebOp, WebValue};

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "status", content = "value", rename_all = "camelCase")]
pub enum Reply {
    Data(serde_json::Value),
    Pick(Pick),
    Applied,
    Unchanged,
    Rejected,
    Cancelled,
    Unsupported,
    Point([f32; 2]),
    Metrics([f32; 3]),
    Text(String),
}

/// A pull subscription. Changes coalesce until consumed by the next handler.
pub struct Changes<T> {
    last: Option<Option<T>>,
}
impl<T: PartialEq + Clone> Changes<T> {
    pub fn poll(&mut self, current: Option<T>) -> Option<Option<T>> {
        if self.last.as_ref() == Some(&current) {
            return None;
        }
        self.last = Some(current.clone());
        Some(current)
    }
}
impl<T> Default for Changes<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

#[derive(Clone)]
pub struct Document(Host);
/// Mounted DOM reference. In a template listener the compiler lowers
/// single-argument custom event dispatch to a resumable listener frame.
/// The former three-argument call must fail in ordinary Rust code.
///
/// ```compile_fail,E0599
/// use ruvue_runtime::app::WebElement;
/// fn legacy(port: &WebElement) {
///     port.dispatch_event("notify", String::from("detail"), true);
/// }
/// ```
#[derive(Clone)]
pub struct WebElement {
    host: Host,
    instance: u64,
}
impl Host {
    pub fn document(&self) -> Document {
        Document(self.clone())
    }
    pub(crate) fn node(&self, instance: u64) -> WebElement {
        WebElement {
            host: self.clone(),
            instance,
        }
    }
    fn find(&self, root: u64, op: WebOp) -> Result<Vec<WebElement>, UnsupportedSelector> {
        match self.invoke(root, op) {
            WebValue::Nodes(ids) => Ok(ids.into_iter().map(|id| self.node(id)).collect()),
            WebValue::InvalidSelector => Err(UnsupportedSelector),
            _ => Ok(vec![]),
        }
    }
    #[doc(hidden)]
    pub fn finish(&self, ticket: u64, reply: Reply) {
        if ticket == 0 {
            return;
        }
        let mut s = self.0.lock().unwrap();
        s.results.insert(ticket, reply);
        if s.results.len() > 256 {
            s.results.pop_first();
        }
    }
    /// One consumer per ticket. Missing and evicted tickets return None.
    pub fn take_result(&self, ticket: u64) -> Option<Reply> {
        self.0.lock().unwrap().results.remove(&ticket)
    }
}

impl ScrollOptions {
    fn normalized(mut self) -> Self {
        for axis in [&mut self.left, &mut self.top].into_iter().flatten() {
            if !axis.is_finite() {
                *axis = 0.;
            }
        }
        self
    }
}

impl Document {
    pub fn get_element_by_id(&self, id: &str) -> Option<WebElement> {
        self.0.find(0, WebOp::ById(id.into())).ok()?.pop()
    }
    /// The document root while its native window is in confirmed fullscreen.
    pub fn fullscreen_element(&self) -> Option<WebElement> {
        self.0.fullscreen_instance().map(|id| self.0.node(id))
    }
    pub fn active_element(&self) -> Option<WebElement> {
        self.0.find(0, WebOp::Active).ok()?.pop()
    }
    pub fn query_selector(&self, s: &str) -> Result<Option<WebElement>, UnsupportedSelector> {
        Ok(self.0.find(0, WebOp::First(s.into()))?.pop())
    }
    pub fn query_selector_all(&self, s: &str) -> Result<Vec<WebElement>, UnsupportedSelector> {
        self.0.find(0, WebOp::All(s.into()))
    }
}
impl WebElement {
    pub(crate) fn listener_target(&self) -> (&Host, u64) {
        (&self.host, self.instance)
    }
    fn call(&self, op: WebOp) -> WebValue {
        self.host.invoke(self.instance, op)
    }
    fn test(&self, op: WebOp) -> bool {
        matches!(self.call(op), WebValue::Bool(true))
    }
    pub fn is_connected(&self) -> bool {
        self.test(WebOp::Connected)
    }
    pub fn matches(&self, s: &str) -> Result<bool, UnsupportedSelector> {
        match self.call(WebOp::Matches(s.into())) {
            WebValue::InvalidSelector => Err(UnsupportedSelector),
            WebValue::Bool(b) => Ok(b),
            _ => Ok(false),
        }
    }
    pub fn query_selector(&self, s: &str) -> Result<Option<Self>, UnsupportedSelector> {
        Ok(self.host.find(self.instance, WebOp::First(s.into()))?.pop())
    }
    pub fn query_selector_all(&self, s: &str) -> Result<Vec<Self>, UnsupportedSelector> {
        self.host.find(self.instance, WebOp::All(s.into()))
    }
    pub fn closest(&self, s: &str) -> Result<Option<Self>, UnsupportedSelector> {
        Ok(self
            .host
            .find(self.instance, WebOp::Closest(s.into()))?
            .pop())
    }
    pub fn parent_element(&self) -> Option<Self> {
        self.host.find(self.instance, WebOp::Parent).ok()?.pop()
    }
    /// Ruvue host extension. Returns the last visible choice without forcing layout.
    pub fn selected_overlay_candidate(&self) -> Option<OverlaySelection> {
        if let WebValue::Overlay(value) = self.call(WebOp::SelectedOverlayCandidate) {
            Some(value)
        } else {
            None
        }
    }

    /// Resolved side, effective anchor, and shifted box for any anchored popup.
    /// Never requests layout. Returns None before placement and after dismissal.
    pub fn overlay_geometry(&self) -> Option<OverlayGeometry> {
        if let WebValue::Geometry(value) = self.call(WebOp::OverlayGeometry) {
            Some(value)
        } else {
            None
        }
    }

    pub fn get_bounding_client_rect(&self) -> Option<DomRect> {
        if let WebValue::Rect(v) = self.call(WebOp::Rect) {
            Some(v)
        } else {
            None
        }
    }
    pub fn computed_style(&self) -> Option<StyleSnapshot> {
        if let WebValue::Style(v) = self.call(WebOp::Style) {
            Some(v)
        } else {
            None
        }
    }
    /// Request HTML activation from a Rust listener. Clicks and custom events
    /// share the current frame's ordering. Like HTMLElement.click, there is
    /// no cancellation result; default actions are decided by the router.
    pub fn click(&self) {
        if let Ok(event) = crate::events::dom::Event::current()
            && let Ok(request) = crate::ListenerDispatch::click(self)
        {
            let _ = event.enqueue_dispatch(request);
        }
    }
    /// Remove focus only if this element is active. Does not move focus to another element.
    pub fn blur(&self) -> bool {
        self.test(WebOp::Blur)
    }
    pub fn focus(&self) -> bool {
        self.test(WebOp::Focus)
    }
    pub fn scroll_to(&self, options: ScrollOptions) -> bool {
        self.test(WebOp::ScrollTo(options.normalized()))
    }
    pub fn scroll_by(&self, options: ScrollOptions) -> bool {
        self.test(WebOp::ScrollBy(options.normalized()))
    }
    pub fn scroll_into_view(&self, options: ScrollIntoViewOptions) -> bool {
        self.test(WebOp::ScrollIntoView(options))
    }
    pub fn set_selection_range(
        &self,
        start: usize,
        end: usize,
        direction: SelectionDirection,
    ) -> bool {
        self.test(WebOp::SetSelectionRange(start, end, direction))
    }
    pub fn selection(&self) -> Option<[usize; 2]> {
        if let WebValue::Selection(v) = self.call(WebOp::Selection) {
            Some(v)
        } else {
            None
        }
    }
    pub fn select(&self) -> bool {
        self.test(WebOp::Select)
    }
    pub fn selected_text(&self) -> Option<String> {
        if let WebValue::Text(v) = self.call(WebOp::SelectedText) {
            Some(v)
        } else {
            None
        }
    }
    pub fn insert_text(&self, text: String) -> bool {
        self.test(WebOp::InsertText(text))
    }
    pub fn undo(&self) -> bool {
        self.test(WebOp::Undo)
    }
    pub fn read_only(&self) -> bool {
        self.test(WebOp::ReadOnly)
    }
    pub fn scroll_top(&self) -> Option<f64> {
        if let WebValue::Number(x) = self.call(WebOp::ScrollTop) {
            Some(x)
        } else {
            None
        }
    }
    pub fn scroll_left(&self) -> Option<f64> {
        if let WebValue::Number(x) = self.call(WebOp::ScrollLeft) {
            Some(x)
        } else {
            None
        }
    }
    fn native(&self, op: NativeOp) -> Option<u64> {
        self.host.submit_native(self.instance, op)
    }
    pub fn measure(&self, width: Option<f32>) -> Option<u64> {
        self.native(NativeOp::Measure(width))
    }
    pub fn announce(&self, text: String, assertive: bool) -> Option<u64> {
        self.native(NativeOp::Announce(text, assertive))
    }
    pub fn cut(&self) -> Option<u64> {
        self.native(NativeOp::Cut)
    }
    pub fn copy(&self) -> Option<u64> {
        self.native(NativeOp::Copy)
    }
    pub fn paste(&self) -> Option<u64> {
        self.native(NativeOp::Paste)
    }
    pub fn listen(&self, listener: Listener) -> Option<u64> {
        self.native(NativeOp::Listen(listener))
    }
    pub fn draw(&self, batch: Vec<Draw>) -> Option<u64> {
        self.native(NativeOp::Drawing(batch))
    }
    /// Synchronously append validated geometry to the current 2D context.
    pub fn submit_canvas(&self, batch: Vec<Paint>) -> bool {
        CanvasBatch::new(batch).is_some_and(|batch| self.test(WebOp::ContextBatch(batch)))
    }
    pub fn paint(&self, batch: Vec<Paint>) -> Option<u64> {
        self.native(NativeOp::Canvas(batch))
    }
    pub fn motion(&self, m: Motion) -> Option<u64> {
        self.native(NativeOp::Motion(m))
    }
    pub fn collection(&self, cmd: Collection) -> Option<u64> {
        self.native(NativeOp::Collection(cmd))
    }
    pub fn profile(&self, enable: bool) -> Option<u64> {
        self.native(NativeOp::Profile(enable))
    }
    pub fn report(&self) -> Option<u64> {
        self.native(NativeOp::Report)
    }
    pub fn next_frame(&self) -> Option<u64> {
        self.native(NativeOp::NextFrame)
    }
    pub fn pick(&self, point: [f32; 2]) -> Option<u64> {
        self.native(NativeOp::Pick(point))
    }
    pub fn scroll_to_key(&self, key: u32) -> Option<u64> {
        self.collection(Collection::Seek(key))
    }
    pub fn scroll_to_index(&self, index: usize) -> Option<u64> {
        self.collection(Collection::SeekIndex(index))
    }
}
