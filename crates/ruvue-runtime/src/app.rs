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
#[derive(Default, Clone, Debug, Serialize)]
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
    pub scroll: Option<(f64, f64)>,
}
#[derive(Default, Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub logical: [f32; 2],
    pub physical: [u32; 2],
    pub dark: bool,
    pub reduced_motion: bool,
    pub mounted: usize,
}
impl Viewport {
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
#[derive(Default)]
struct State {
    track: bool,
    clipboard: Option<Clipboard>,
    processing: bool,
    reply: Option<Result<Option<String>, String>>,
    picks: BTreeMap<String, (u64, Pick)>,
    view: Option<Viewport>,
    nodes: BTreeMap<String, Element>,
    queue: VecDeque<(String, u64, Action)>,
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
        let mut s = self.0.lock().unwrap();
        let Some(node) = s.nodes.get(id) else {
            return false;
        };
        if s.queue.len() >= 256
            || node.hidden
            || node.disabled
            || node.composing
            || match &op {
                Action::Pick(point) => !node.drawing || !point.iter().all(|v| v.is_finite()),
                Action::Focus | Action::Scroll(_) => false,
                Action::Insert(_)
                | Action::Backspace
                | Action::Delete
                | Action::Undo
                | Action::Redo => !node.editor || node.read_only,
                Action::Select(_) => node.selection.is_none(),
                _ => !node.editor,
            }
            || matches!(&op,Action::Insert(t) if t.len()>65536)
            || matches!(op,Action::Scroll(p) if !p.iter().all(|x|x.is_finite()))
        {
            return false;
        }
        let instance = node.instance;
        if let Some(send) = &s.window
            && !send(Window::Redraw)
        {
            return false;
        }
        if matches!(op, Action::Pick(_)) {
            s.picks.remove(id);
        }
        s.queue.push_back((id.into(), instance, op));
        true
    }
    #[doc(hidden)]
    pub fn publish(&self, view: Viewport, nodes: BTreeMap<String, Element>) {
        let mut s = self.0.lock().unwrap();
        s.picks
            .retain(|id, (instance, _)| nodes.get(id).is_some_and(|n| n.instance == *instance));
        s.view = Some(view);
        s.nodes = nodes;
    }
    #[doc(hidden)]
    pub fn drain(&self) -> VecDeque<(String, u64, Action)> {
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
                "act" | "window" | "clipboard" | "takeClipboard"
            )
        {
            return Ok(Text(if args.is_empty() { "null" } else { "false" }.into()));
        }
        let value = match (name.as_str(), args) {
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
