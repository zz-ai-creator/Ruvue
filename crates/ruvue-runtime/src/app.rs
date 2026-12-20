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
pub enum Window {
    Title(String),
    Minimize(bool),
    Maximize(bool),
    Restore,
    Visible(bool),
    Focus,
    Close,
    Fullscreen(bool),
    Decorations(bool),
    Resizable(bool),
    Resize([u32; 2]),
    Limits(Option<[u32; 2]>, Option<[u32; 2]>),
    Monitor(usize, [i32; 2]),
    Drag,
    Redraw,
    UpdateInterval(u32),
}
impl Window {
    fn valid(&self) -> bool {
        match self {
            Self::Title(t) => t.len() <= 16384 && !t.contains('\0'),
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
pub enum Action {
    Listen(Listener),
    Canvas(Vec<Paint>),
    Drawing(Vec<Draw>),
    Motion(Motion),
    Collection(Collection),
    Profile(bool),
    Report,
    NextFrame,
    FirstFocus,
    ScrollBy([f64; 2]),
    Smooth([f64; 2], u32),
    StopScroll,
    Top,
    Bottom,
    Reveal,
    Local([i32; 2]),
    Measure(Option<f32>),
    ExtendLeft,
    ExtendRight,
    ExtendUp,
    ExtendDown,
    ExtendHome,
    ExtendEnd,
    Type(String),
    PlaceCaret([i32; 2], bool),
    Copy,
    Cut,
    Paste,
    Selected,
    SelectText([usize; 2]),
    ClearSelection,
    SelectionText,
    Announce(String, bool),
    Focus,
    Pick([f32; 2]),
    Scroll([f64; 2]),
    Select([usize; 2]),
    SelectAll,
    Insert(String),
    Undo,
    Redo,
    Backspace,
    Delete,
    Home,
    End,
    Left,
    Right,
    Up,
    Down,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    pub instance: u64,
    pub drawing: bool,
    pub editor: bool,
    pub bounds: Option<[f32; 4]>,
    pub focused: bool,
    pub disabled: bool,
    pub hidden: bool,
    pub selection: Option<[usize; 2]>,
    pub composing: bool,
    pub read_only: bool,
    pub canvas: bool,
    pub horizontal: Option<(f64, f64)>,
    pub hovered: bool,
    pub pressed: bool,
    pub invalid: bool,
    pub caret: Option<[i32; 3]>,
    pub scroll: Option<(f64, f64)>,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub logical: [f32; 2],
    pub physical: [u32; 2],
    pub dark: bool,
    pub reduced_motion: bool,
    pub mounted: usize,
}
impl Viewport {
    pub fn physical_point(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        if self.logical.iter().any(|v| *v <= 0.) {
            return None;
        }
        Some(std::array::from_fn(|i| {
            p[i] * self.physical[i] as f32 / self.logical[i]
        }))
    }
    pub fn logical_point(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        if self.physical.contains(&0) {
            return None;
        }
        Some(std::array::from_fn(|i| {
            p[i] * self.logical[i] / self.physical[i] as f32
        }))
    }
}
#[derive(Debug, Clone, Serialize)]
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
mod windows;
pub use windows::*;
mod tools;
pub use tools::*;
mod references;
pub use references::*;
#[derive(Default)]
struct State {
    desktop: Option<DesktopPort>,
    revision: u64,
    index: Vec<MountedElement>,
    next: u64,
    results: BTreeMap<u64, Reply>,
    track: bool,
    files: file_clipboard::Slot,
    clipboard: Option<Clipboard>,
    processing: bool,
    reply: Option<Result<Option<String>, String>>,
    picks: BTreeMap<String, (u64, Pick)>,
    view: Option<Viewport>,
    nodes: BTreeMap<String, Element>,
    queue: VecDeque<(String, u64, Action, u64)>,
    window: Option<Box<dyn Fn(Window) -> bool + Send + Sync>>,
}
/// Last presented data and bounded requests for one application window.
/// Obtain this port from [crate::tasks::Tasks::host].
#[derive(Default, Clone)]
pub struct Host(Arc<Mutex<State>>);
impl Host {
    #[doc(hidden)]
    pub fn connect(&self, send: impl Fn(Window) -> bool + Send + Sync + 'static) {
        self.0.lock().unwrap().window = Some(Box::new(send));
    }
    #[doc(hidden)]
    pub fn track(&self) {
        self.0.lock().unwrap().track = true;
    }
    #[doc(hidden)]
    pub fn tracking(&self) -> bool {
        self.0.lock().unwrap().track
    }
    pub fn clipboard(&self, op: Clipboard) -> bool {
        let mut s = self.0.lock().unwrap();
        if s.processing
            || s.files.busy()
            || s.clipboard.is_some()
            || s.reply.is_some()
            || matches!(&op,Clipboard::Write(t) if t.len()>1048576)
            || !s.window.as_ref().is_some_and(|send| send(Window::Redraw))
        {
            return false;
        }
        s.clipboard = Some(op);
        true
    }
    pub fn take_clipboard(&self) -> Option<Result<Option<String>, String>> {
        self.0.lock().unwrap().reply.take()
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
            s.reply = Some(reply);
        }
    }
    pub fn pick(&self, id: &str) -> Option<Pick> {
        self.0.lock().unwrap().picks.get(id).map(|(_, p)| p.clone())
    }
    #[doc(hidden)]
    pub fn picked(&self, id: &str, instance: u64, pick: Pick) {
        self.0
            .lock()
            .unwrap()
            .picks
            .insert(id.into(), (instance, pick));
    }
    /// True means queued, not that the window manager applied the change.
    pub fn window(&self, op: Window) -> bool {
        op.valid()
            && self
                .0
                .lock()
                .unwrap()
                .window
                .as_ref()
                .is_some_and(|send| send(op))
    }
    pub fn viewport(&self) -> Option<Viewport> {
        self.0.lock().unwrap().view.clone()
    }
    pub fn element(&self, id: &str) -> Option<Element> {
        self.0.lock().unwrap().nodes.get(id).cloned()
    }
    pub fn act(&self, id: &str, op: Action) -> bool {
        self.enqueue(id, None, op, false).is_some()
    }
    fn enqueue(&self, id: &str, instance: Option<u64>, op: Action, receipt: bool) -> Option<u64> {
        let mut s = self.0.lock().unwrap();
        let node = if let Some(i) = instance {
            &s.index
                .iter()
                .find(|m| m.node.instance == i && m.id == id)?
                .node
        } else {
            s.nodes.get(id)?
        };
        if s.queue.len() >= 256
            || node.hidden
            || node.disabled
            || node.composing
            || match &op {
                Action::Listen(a) => !a.valid(),
                Action::Canvas(cmds) => !valid_canvas(cmds),
                Action::Drawing(cmds) => !valid_drawing(cmds),
                Action::Motion(cmd) => !cmd.valid(),
                Action::Collection(cmd) => !receipt || !cmd.valid(),
                Action::Profile(_) | Action::Report | Action::NextFrame => !receipt,
                Action::Pick(point) => !node.drawing || !point.iter().all(|v| v.is_finite()),
                Action::Focus
                | Action::Scroll(_)
                | Action::ScrollBy(_)
                | Action::Top
                | Action::Bottom
                | Action::StopScroll
                | Action::Reveal
                | Action::FirstFocus
                | Action::Local(_)
                | Action::ClearSelection
                | Action::SelectionText
                | Action::SelectText(_) => false,
                Action::Announce(t, _) => t.is_empty() || t.len() > 65536,
                Action::Smooth(p, ms) => *ms == 0 || !p.iter().all(|x| x.is_finite()),
                Action::Measure(w) => w.is_some_and(|x| !x.is_finite() || x < 0.),
                Action::Copy | Action::Selected => node.selection.is_none(),
                Action::Cut => node.selection.is_none() || node.read_only,
                Action::Paste | Action::Type(_) => !node.editor || node.read_only,
                Action::Insert(_)
                | Action::Backspace
                | Action::Delete
                | Action::Undo
                | Action::Redo => !node.editor || node.read_only,
                Action::Select(_) => node.selection.is_none(),
                _ => !node.editor,
            }
            || matches!(&op,Action::Insert(t)|Action::Type(t) if t.len()>65536)
            || matches!(op,Action::Scroll(p)|Action::ScrollBy(p) if !p.iter().all(|x|x.is_finite()))
        {
            return None;
        }
        let instance = node.instance;
        if let Some(send) = &s.window
            && !send(Window::Redraw)
        {
            return None;
        }
        if matches!(op, Action::Pick(_)) {
            s.picks.remove(id);
        }
        let ticket = if receipt {
            s.next += 1;
            s.next
        } else {
            0
        };
        s.queue.push_back((id.into(), instance, op, ticket));
        Some(ticket)
    }
    #[doc(hidden)]
    pub fn publish(&self, view: Viewport, nodes: BTreeMap<String, Element>) {
        let index = nodes
            .iter()
            .map(|(id, node)| MountedElement {
                id: id.clone(),
                is_alias: false,
                tag: String::new(),
                classes: vec![],
                style: None,
                node: node.clone(),
                parents: vec![],
            })
            .collect();
        self.publish_frame(view, nodes, index)
    }
    #[doc(hidden)]
    pub fn publish_frame(
        &self,
        view: Viewport,
        nodes: BTreeMap<String, Element>,
        index: Vec<MountedElement>,
    ) {
        let mut s = self.0.lock().unwrap();
        if s.index != index || s.view.as_ref() != Some(&view) {
            s.revision += 1;
        }
        s.index = index;
        s.picks
            .retain(|id, (instance, _)| nodes.get(id).is_some_and(|n| n.instance == *instance));
        s.view = Some(view);
        s.nodes = nodes;
    }
    #[doc(hidden)]
    pub fn drain(&self) -> VecDeque<(String, u64, Action, u64)> {
        std::mem::take(&mut self.0.lock().unwrap().queue)
    }
    #[doc(hidden)]
    pub fn install(&self, engine: &mut dyn crate::ScriptEngine) -> crate::Result<()> {
        self.install_guarded(engine, std::rc::Rc::default())
    }
    pub(crate) fn install_guarded(
        &self,
        engine: &mut dyn crate::ScriptEngine,
        trial: std::rc::Rc<std::cell::Cell<bool>>,
    ) -> crate::Result<()> {
        let host = self.clone();
        engine.register(
            "__rvHost",
            Box::new(move |args| host.dispatch(args, trial.get())),
        )
    }
    fn dispatch(&self, args: &[crate::Value], trial: bool) -> crate::Result<crate::Value> {
        use crate::Value::String as Text;
        let err = |e: serde_json::Error| crate::Error::Type(e.to_string());
        let Some((Text(name), args)) = args.split_first() else {
            return Err(crate::Error::Type("Missing host request".into()));
        };
        if trial
            && matches!(
                name.as_str(),
                "openWindow"
                    | "takeWindowEvents"
                    | "postWindow"
                    | "guardClose"
                    | "resolveClose"
                    | "requestClose"
                    | "queryWindow"
            )
        {
            return Ok(Text(
                match name.as_str() {
                    "openWindow" => "null",
                    "takeWindowEvents" => "[]",
                    _ => "false",
                }
                .into(),
            ));
        }
        if trial
            && matches!(
                name.as_str(),
                "request" | "takeResult" | "act" | "window" | "clipboard" | "takeClipboard"
            )
        {
            return Ok(Text(if args.is_empty() { "null" } else { "false" }.into()));
        }
        let value = match (name.as_str(), args) {
            ("revision", []) => serde_json::json!(self.revision()),
            ("mountedQuery", [Text(mode), Text(input)]) => {
                let doc = self.mounted_document();
                let found = match mode.as_str() {
                    "active" => Ok(doc.active_element().into_iter().collect()),
                    "id" => Ok(doc.get_element_by_id(input).into_iter().collect()),
                    "first" => doc
                        .query_selector(input)
                        .map(|one| one.into_iter().collect()),
                    "all" => doc.query_selector_all(input),
                    _ => return Err(crate::Error::Type("Unknown query".into())),
                };
                serde_json::json!(found.ok().map(|items| {
                    items
                        .iter()
                        .map(|item| (item.id.clone(), item.instance().to_string()))
                        .collect::<Vec<_>>()
                }))
            }
            ("syntheticPlan", [Text(token), Text(bubbles)]) => {
                serde_json::json!(self.synthetic_plan(token, bubbles == "true"))
            }
            ("classList", [Text(id), Text(token)]) => {
                serde_json::json!(self.pinned(id, token).and_then(|el| el.class_list()))
            }
            ("styleSnapshot", [Text(id), Text(token)]) => {
                serde_json::json!(self.pinned(id, token).and_then(|el| el.style_snapshot()))
            }
            ("observeLayout", [Text(id), Text(token)]) => {
                serde_json::json!(self.pinned(id, token).and_then(|el| el.observe_layout()))
            }
            ("layoutRect", [Text(id), Text(token)]) => {
                serde_json::json!(self.pinned(id, token).and_then(|el| el.layout_rect()))
            }
            ("elementQuery", [Text(id), Text(token), Text(mode), Text(input)]) => {
                let el = self
                    .pinned(id, token)
                    .ok_or_else(|| crate::Error::Type("Invalid element token".into()))?;
                let result: Result<Vec<ElementRef>, UnsupportedSelector> = match mode.as_str() {
                    "first" => el.query_selector(input).map(|n| n.into_iter().collect()),
                    "all" => el.query_selector_all(input),
                    "parent" => Ok(el.parent_element().into_iter().collect()),
                    "closest" => el.closest(input).map(|n| n.into_iter().collect()),
                    "matches" => el
                        .matches(input)
                        .map(|yes| if yes { vec![el] } else { vec![] }),
                    _ => return Err(crate::Error::Type("Unknown element query".into())),
                };
                serde_json::json!(result.ok().map(|items| {
                    items
                        .into_iter()
                        .map(|m| (m.id.clone(), m.instance().to_string()))
                        .collect::<Vec<_>>()
                }))
            }
            ("refs", [Text(id), Text(scope)]) => serde_json::json!(
                self.elements(id, scope.parse().ok())
                    .iter()
                    .map(|e| e.instance().to_string())
                    .collect::<Vec<_>>()
            ),
            ("snapshot", [Text(id), Text(token)]) => serde_json::json!(self.lookup(id, token)),
            ("request", [Text(id), Text(token), Text(raw)]) => serde_json::json!(
                token
                    .parse()
                    .ok()
                    .and_then(|i| self.enqueue(id, Some(i), serde_json::from_str(raw).ok()?, true))
                    .map(|n| n.to_string())
            ),
            ("takeResult", [Text(token)]) => {
                serde_json::json!(token.parse().ok().and_then(|i| self.take_result(i)))
            }
            ("track", []) => {
                self.track();
                serde_json::Value::Null
            }
            ("takeClipboard", []) => serde_json::json!(self.take_clipboard()),
            ("clipboard", [Text(raw)]) => {
                serde_json::json!(self.clipboard(serde_json::from_str(raw).map_err(err)?))
            }
            ("pick", [Text(id)]) => serde_json::json!(self.pick(id)),
            ("env", []) => {
                serde_json::json!({"platform":PLATFORM,"arch":ARCH,"family":FAMILY,"debug":DEBUG})
            }
            ("windowInfo", []) => serde_json::json!(self.window_info()),
            ("windowState", []) => serde_json::json!(self.window_state()),
            ("openWindow", [Text(raw)]) => {
                serde_json::json!(self.open_window(serde_json::from_str(raw).map_err(err)?))
            }
            ("takeWindowEvents", []) => serde_json::json!(self.take_window_events()),
            ("postWindow", [Text(id), Text(body)]) => serde_json::json!(self.post_window(id, body)),
            ("queryWindow", []) => serde_json::json!(self.query_window()),
            ("guardClose", [crate::Value::Bool(on)]) => serde_json::json!(self.guard_close(*on)),
            ("requestClose", []) => serde_json::json!(self.request_close()),
            ("resolveClose", [Text(id), crate::Value::Bool(allow)]) => {
                serde_json::json!(self.resolve_close(id, *allow))
            }
            ("viewport", []) => serde_json::json!(self.viewport()),
            ("element", [Text(id)]) => serde_json::json!(self.element(id)),
            ("window", [Text(raw)]) => {
                serde_json::json!(self.window(serde_json::from_str(raw).map_err(err)?))
            }
            ("act", [Text(id), Text(raw)]) => {
                serde_json::json!(self.act(id, serde_json::from_str(raw).map_err(err)?))
            }
            _ => return Err(crate::Error::Type("Invalid host request".into())),
        };
        Ok(Text(value.to_string()))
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
            ..Default::default()
        };
        assert_eq!(v.logical_point([10., 20.]), Some([5., 10.]));
    }
    #[test]
    fn desktop_requests_and_stale_ids() {
        let h = Host::default();
        let command = [
            crate::Value::String("window".into()),
            crate::Value::String("\"redraw\"".into()),
        ];
        assert!(!h.window(Window::Close));
        assert!(!h.clipboard(Clipboard::Read));
        h.connect(|op| !matches!(op, Window::Close));
        assert_eq!(
            h.dispatch(&command, true).unwrap(),
            crate::Value::String("false".into())
        );
        assert_eq!(
            h.dispatch(&command, false).unwrap(),
            crate::Value::String("true".into())
        );
        assert!(!h.window(Window::Close));
        assert!(h.window(Window::Title("Demo".into())));
        assert!(!h.window(Window::Resize([0, 50])));
        assert!(!h.window(Window::Limits(Some([50, 30]), Some([10, 60]))));
        assert!(h.clipboard(Clipboard::Read));
        assert!(!h.clipboard(Clipboard::Read));
        h.service_clipboard(|_| Ok(Some("hello".into())));
        assert_eq!(h.take_clipboard(), Some(Ok(Some("hello".into()))));
        assert!(h.take_clipboard().is_none());
        let mount = |instance| {
            h.publish(
                Viewport::default(),
                BTreeMap::from([(
                    "test".into(),
                    Element {
                        instance,
                        ..Default::default()
                    },
                )]),
            )
        };
        mount(10);
        assert!(h.act("test", Action::Focus));
        h.picked(
            "test",
            10,
            Pick {
                point: [2., 3.],
                shape: Some("1".into()),
            },
        );
        mount(11);
        assert!(h.pick("test").is_none());
        assert_eq!(h.drain()[0].1, 10);
        assert!(!h.act("missing", Action::Focus));
    }
}
