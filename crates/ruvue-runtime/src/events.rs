//! Synchronous UI-thread event dispatch. No Scene references cross callbacks.
mod clipboard;
mod drag;
pub use drag::{DataTransfer, DragSession, ScopedTransfer};
mod form;
pub use clipboard::{ClipboardAction, ClipboardDecision};
pub use form::FormData;
mod pointer;
pub use ruvue_view::events::{Flag, Kind};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};
static NEXT: AtomicU64 = AtomicU64::new(1);
fn unique() -> u64 {
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
        .expect("identity space exhausted")
}
/// Never recycled, including across trees and remounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Element(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token(u64);
#[derive(Default, Clone, Copy, Debug)]
pub struct Options {
    pub capture: bool,
    pub once: bool,
    pub passive: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Capture,
    Target,
    Bubble,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unmounted,
    Reentrant,
    InactivePointer,
    WrongInterface,
    InvalidFlags,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Modifiers {
    pub ctrl_key: bool,
    pub shift_key: bool,
    pub alt_key: bool,
    pub meta_key: bool,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Pointer {
    pub pointer_id: i32,
    pub pointer_type: &'static str,
    pub is_primary: bool,
    pub pressure: f32,
    pub width: f64,
    pub height: f64,
    pub screen_x: f64,
    pub screen_y: f64,
    pub page_x: f64,
    pub page_y: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub movement_x: f64,
    pub movement_y: f64,
    pub detail: i32,
    pub related_target: Option<Element>,
    pub client_x: f64,
    pub client_y: f64,
    pub button: i16,
    pub buttons: u16,
    pub modifiers: Modifiers,
}
#[derive(Clone, Debug)]
pub struct Key {
    pub key: String,
    pub code: String,
    pub repeat: bool,
    pub is_composing: bool,
    pub modifiers: Modifiers,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DeltaMode {
    Pixel,
    Line,
    Page,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleState {
    Open,
    Closed,
}
/// Only data authorized for this dispatch. No direct access to the OS clipboard.
#[derive(Clone, Debug, Default)]
pub struct Transfer {
    /// True only on dragend after a target accepted the drop.
    pub dropped: bool,
    pub strings: Vec<(String, String)>,
    pub files: Vec<std::path::PathBuf>,
}
#[derive(Clone, Debug)]
pub enum Data {
    Base,
    /// Editor value at user commitment, before any blur handler runs.
    TextCommit(String),
    /// Selected option value at dispatch. Both notifications use Event.
    SelectValue(String),
    Pointer(Pointer),
    Mouse(Pointer),
    Wheel {
        mouse: Pointer,
        delta: [f64; 3],
        mode: DeltaMode,
    },
    Composition(String),
    Clipboard(Transfer),
    Submit {
        submitter: Option<Element>,
    },
    FormData(FormData),
    Toggle {
        old_state: ToggleState,
        new_state: ToggleState,
        source: Option<Element>,
    },
    Drag {
        mouse: Pointer,
        transfer: Transfer,
    },
    Transition {
        property_name: String,
        elapsed_time: f64,
        pseudo_element: String,
    },
    Animation {
        animation_name: String,
        elapsed_time: f64,
        pseudo_element: String,
    },
    Keyboard(Key),
    Input {
        /// Committed editor value at dispatch. Never populated for passwords.
        target_value: Option<Rc<str>>,
        data: Option<String>,
        input_type: String,
        is_composing: bool,
    },
    Focus {
        related_target: Option<Element>,
    },
}
pub struct Event {
    kind: Kind,
    data: Data,
    time: Instant,
    bubbles: bool,
    cancelable: bool,
    active: Cell<bool>,
    prevented: Cell<bool>,
}
impl Event {
    /// Synthetic events cannot claim trusted provenance. Conditional flags must be supplied by the producer.
    pub fn new(kind: Kind, data: Data, bubbles: bool, cancelable: bool) -> Result<Self, Error> {
        let spec = kind.spec();
        for (flag, value) in [(spec.bubbles, bubbles), (spec.cancelable, cancelable)] {
            if matches!((flag, value), (Flag::Yes, false) | (Flag::No, true)) {
                return Err(Error::InvalidFlags);
            }
        }
        let interface = match &data {
            Data::Base => "Event",
            Data::SelectValue(_) if matches!(kind, Kind::Input | Kind::Change) => "Event",
            Data::SelectValue(_) => return Err(Error::WrongInterface),
            Data::TextCommit(_) if kind == Kind::Change => "Event",
            Data::TextCommit(_) => return Err(Error::WrongInterface),
            Data::Mouse(_) => "MouseEvent",
            Data::Wheel { .. } => "WheelEvent",
            Data::Composition(_) => "CompositionEvent",
            Data::Clipboard(_) => "ClipboardEvent",
            Data::Submit { .. } => "SubmitEvent",
            Data::FormData(_) => "FormDataEvent",
            Data::Toggle { .. } => "ToggleEvent",
            Data::Drag { .. } => "DragEvent",
            Data::Transition { .. } => "TransitionEvent",
            Data::Animation { .. } => "AnimationEvent",
            Data::Pointer(_) => "PointerEvent",
            Data::Keyboard(_) => "KeyboardEvent",
            Data::Input { .. } => "InputEvent",
            Data::Focus { .. } => "FocusEvent",
        };
        if !spec.core_payloads().contains(&interface) {
            return Err(Error::WrongInterface);
        }
        Ok(Self {
            kind,
            data,
            time: Instant::now(),
            bubbles,
            cancelable,
            active: Cell::new(false),
            prevented: Cell::new(false),
        })
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn data(&self) -> &Data {
        &self.data
    }
    pub fn default_prevented(&self) -> bool {
        self.prevented.get()
    }
    pub fn bubbles(&self) -> bool {
        self.bubbles
    }
    pub fn cancelable(&self) -> bool {
        self.cancelable
    }
    pub fn time_stamp(&self) -> Instant {
        self.time
    }
    pub fn composed(&self) -> bool {
        self.kind.spec().composed
    }
    pub fn is_trusted(&self) -> bool {
        false
    }
}
/// Owned logical path for a queued Rust handler. Entries are authored IDs,
/// ordered from target to root. Position, not an ID string, identifies the current node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventPath {
    ids: Vec<String>,
    current: usize,
}
impl EventPath {
    pub fn ids(&self) -> &[String] {
        &self.ids
    }
    pub fn current_index(&self) -> usize {
        self.current
    }
    #[doc(hidden)]
    pub fn from_event_json(json: &str) -> crate::Result<Self> {
        let bad = || crate::Error::Type("Invalid event path".into());
        let (current, ids): (usize, Vec<String>) = serde_json::from_str(json).map_err(|_| bad())?;
        if current >= ids.len() {
            return Err(bad());
        }
        Ok(Self { ids, current })
    }
}
/// Owned common Event fields as seen by one native listener. No live handles
/// or cancellation methods escape the synchronous UI dispatch.
/// ```compile_fail
/// use ruvue_runtime::events::EventSnapshot;
/// fn too_late(e: EventSnapshot) { e.prevent_default(); }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct EventSnapshot {
    pub kind: Kind,
    pub phase: Phase,
    /// Milliseconds since the router's monotonic time origin.
    pub time_stamp: f64,
    pub bubbles: bool,
    pub cancelable: bool,
    pub default_prevented: bool,
    pub is_trusted: bool,
    pub composed: bool,
    path: EventPath,
}
impl EventSnapshot {
    pub fn target_id(&self) -> &str {
        &self.path.ids[0]
    }
    pub fn current_target_id(&self) -> &str {
        &self.path.ids[self.path.current]
    }
    pub fn composed_path(&self) -> &EventPath {
        &self.path
    }
    pub fn event_type(&self) -> &'static str {
        self.kind.spec().name
    }
    pub fn event_phase(&self) -> u8 {
        match self.phase {
            Phase::Capture => 1,
            Phase::Target => 2,
            Phase::Bubble => 3,
        }
    }
    #[doc(hidden)]
    pub fn from_projection(
        name: &str,
        phase: f64,
        time_stamp: f64,
        flags: [bool; 5],
        path: &str,
    ) -> crate::Result<Self> {
        let bad = || crate::Error::Type("Invalid native event snapshot".into());
        let kind = Kind::parse(name).ok_or_else(bad)?;
        let phase = match phase {
            1.0 => Phase::Capture,
            2.0 => Phase::Target,
            3.0 => Phase::Bubble,
            _ => return Err(bad()),
        };
        let path = EventPath::from_event_json(path)?;
        if !time_stamp.is_finite()
            || time_stamp < 0.
            || (phase == Phase::Target) != (path.current == 0)
        {
            return Err(bad());
        }
        let [bubbles, cancelable, default_prevented, is_trusted, composed] = flags;
        if default_prevented && !cancelable {
            return Err(bad());
        }
        Ok(Self {
            kind,
            phase,
            time_stamp,
            bubbles,
            cancelable,
            default_prevented,
            is_trusted,
            composed,
            path,
        })
    }
}
/// A listener may retain copied payloads but cannot retain dispatch authority.
/// ```compile_fail
/// use ruvue_runtime::events::Context;
/// fn escape<'a>(c:&'a Context<'a>)->&'static Context<'static>{c}
/// ```
pub struct Context<'a> {
    pub event: &'a Event,
    pub current_target: Element,
    pub phase: Phase,
    path: &'a [Element],
    current_index: usize,
    passive: bool,
    transfer_output: Option<&'a RefCell<Option<String>>>,
    drag_access: Option<&'a drag::DragAccess<'a>>,
    stopped: &'a Cell<bool>,
    immediate: &'a Cell<bool>,
}
impl Context<'_> {
    pub fn target(&self) -> Element {
        self.path[0]
    }
    pub fn composed_path(&self) -> &[Element] {
        self.path
    }
    /// Apply template event controls synchronously, after modifier guards.
    pub fn apply_controls(&self, handler: &str) -> bool {
        let Some(steps) = event_binding::control_steps(handler) else {
            return false;
        };
        let mut bytes = steps.bytes();
        while let Some(mut step) = bytes.next() {
            if matches!(step, b'?' | b'!') {
                let condition = match bytes.next().unwrap() {
                    b'b' => self.event.bubbles(),
                    b'c' => self.event.cancelable(),
                    b'd' => self.event.default_prevented(),
                    b'o' => self.event.composed(),
                    b't' => self.event.is_trusted(),
                    b's' => modifiers(self.event.data()).shift_key,
                    b'a' => modifiers(self.event.data()).alt_key,
                    b'm' => modifiers(self.event.data()).meta_key,
                    b'k' => modifiers(self.event.data()).ctrl_key,
                    b'r' => matches!(self.event.data(),Data::Keyboard(k) if k.repeat),
                    _ => unreachable!(),
                };
                let run = condition == (step == b'?');
                step = bytes.next().unwrap();
                if !run {
                    continue;
                }
            }
            match step {
                b'p' => self.prevent_default(),
                b's' => self.stop_propagation(),
                b'i' => self.stop_immediate_propagation(),
                _ => unreachable!(),
            }
        }
        true
    }
    pub fn stop_propagation(&self) {
        self.stopped.set(true)
    }
    pub fn stop_immediate_propagation(&self) {
        self.stop_propagation();
        self.immediate.set(true)
    }
    pub fn prevent_default(&self) {
        if self.event.cancelable && !self.passive {
            self.event.prevented.set(true)
        }
    }
}
type Callback = Rc<dyn Fn(&Router, &Context<'_>)>;
struct Listener {
    removed: Cell<bool>,
    id: Token,
    kind: Kind,
    options: Options,
    callback: Callback,
}
/// Live HTML checkbox properties, distinct from the bound application model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckboxState {
    pub checked: bool,
    pub indeterminate: bool,
}
struct Node {
    scroll: [f64; 2],
    id: Option<String>,
    radio: Option<Rc<str>>,
    checkbox: Option<CheckboxState>,
    parent: Option<Element>,
    listeners: Vec<Rc<Listener>>,
}
#[derive(Default)]
pub struct Router {
    origin: std::cell::OnceCell<Instant>,
    constructing: RefCell<std::collections::HashSet<Element>>,
    selected: RefCell<HashMap<Rc<str>, Element>>,
    pointers: RefCell<HashMap<i32, pointer::Stream>>,
    nodes: RefCell<HashMap<Element, Node>>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub default_prevented: bool,
    pub target_alive: bool,
}
impl Router {
    /// Nearest common inclusive ancestor of two still-mounted event targets.
    pub fn common_target(&self, a: Element, b: Element) -> Option<Element> {
        let nodes = self.nodes.borrow();
        if a == b {
            return nodes.contains_key(&a).then_some(a);
        }
        let mut path = std::collections::HashSet::new();
        let mut cursor = Some(a);
        while let Some(id) = cursor {
            path.insert(id);
            cursor = nodes.get(&id)?.parent;
        }
        cursor = Some(b);
        while let Some(id) = cursor {
            if path.contains(&id) {
                return Some(id);
            }
            cursor = nodes.get(&id)?.parent;
        }
        None
    }
    /// Check a bubbling event path without firing listeners or consuming once.
    pub fn listens_on_path(&self, target: Element, kinds: &[Kind]) -> bool {
        let nodes = self.nodes.borrow();
        let mut cursor = Some(target);
        while let Some(at) = cursor {
            let Some(node) = nodes.get(&at) else {
                return false;
            };
            if node
                .listeners
                .iter()
                .any(|l| !l.removed.get() && kinds.contains(&l.kind))
            {
                return true;
            }
            cursor = node.parent;
        }
        false
    }
    /// Sever the edge to the still-mounted parent before terminal events.
    /// Listeners and descendant links remain valid until unmount.
    #[doc(hidden)]
    pub fn detach_branch(&self, at: Element, removed: &std::collections::HashSet<Element>) {
        let mut nodes = self.nodes.borrow_mut();
        let mut root = at;
        while let Some(node) = nodes.get_mut(&root) {
            match node.parent {
                Some(parent) if removed.contains(&parent) => root = parent,
                _ => {
                    node.parent = None;
                    break;
                }
            }
        }
    }
    pub fn mounted(&self, at: Element) -> bool {
        self.nodes.borrow().contains_key(&at)
    }
    /// Capture the dispatch state now. Later listeners may change the cancellation
    /// flag, and the worker must not borrow a live element or dispatch context.
    pub fn project_common(&self, ctx: &Context<'_>, out: &mut Vec<crate::Value>) {
        self.project_listener(ctx, out, true);
    }
    #[doc(hidden)]
    pub fn project_listener(
        &self,
        ctx: &Context<'_>,
        out: &mut Vec<crate::Value>,
        include_path: bool,
    ) {
        use crate::Value as V;
        let event = ctx.event;
        let origin = *self.origin.get_or_init(Instant::now);
        let phase = match ctx.phase {
            Phase::Capture => 1.,
            Phase::Target => 2.,
            Phase::Bubble => 3.,
        };
        let nodes = self.nodes.borrow();
        let id = |key: &Element| {
            nodes
                .get(key)
                .and_then(|n| n.id.as_deref())
                .unwrap_or_default()
        };
        let fields = [
            V::String(event.kind().spec().name.into()),
            V::String(id(&ctx.target()).into()),
            V::String(id(&ctx.current_target).into()),
            V::Number(phase),
            V::Number(
                event
                    .time_stamp()
                    .saturating_duration_since(origin)
                    .as_secs_f64()
                    * 1000.,
            ),
            V::Bool(event.bubbles()),
            V::Bool(event.cancelable()),
            V::Bool(event.default_prevented()),
            V::Bool(event.is_trusted()),
            V::Bool(event.composed()),
        ];
        const {
            assert!(ruvue_view::event_binding::COMMON.len() == 11);
        }
        out.extend(fields);
        if include_path {
            let ids = ctx.path.iter().map(id).collect::<Vec<_>>();
            let path = serde_json::to_string(&(ctx.current_index, ids)).expect("event path ids");
            out.push(V::String(path));
        }
    }
    pub fn mount(&self, parent: Option<Element>) -> Result<Element, Error> {
        self.origin.get_or_init(Instant::now);
        let mut nodes = self.nodes.borrow_mut();
        if parent.is_some_and(|p| !nodes.contains_key(&p)) {
            return Err(Error::Unmounted);
        }
        let id = Element(unique());
        nodes.insert(
            id,
            Node {
                scroll: [0.; 2],
                parent,
                id: None,
                checkbox: None,
                radio: None,
                listeners: Vec::new(),
            },
        );
        Ok(id)
    }
    /// The authored element id. An anonymous element has an empty id.
    pub fn set_id(&self, at: Element, id: Option<&str>) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        if node.id.as_deref() != id {
            node.id = id.map(str::to_owned);
        }
        Ok(())
    }
    pub fn id(&self, at: Element) -> Option<String> {
        self.nodes
            .borrow()
            .get(&at)
            .map(|n| n.id.clone().unwrap_or_default())
    }
    /// Last observed logical CSS pixel offsets. Dispatch updates these before capture.
    pub fn scroll_offset(&self, at: Element) -> Option<[f64; 2]> {
        self.nodes.borrow().get(&at).map(|node| node.scroll)
    }
    #[doc(hidden)]
    pub fn set_scroll_offset(&self, at: Element, offset: [f64; 2]) {
        if let Some(node) = self.nodes.borrow_mut().get_mut(&at) {
            node.scroll = offset;
        }
    }
    pub fn unmount(&self, id: Element) -> bool {
        let mut nodes = self.nodes.borrow_mut();
        if !nodes.contains_key(&id) {
            return false;
        }
        let mut children: HashMap<Element, Vec<Element>> = HashMap::new();
        for (&key, n) in nodes.iter() {
            if let Some(p) = n.parent {
                children.entry(p).or_default().push(key)
            }
        }
        let mut stack = vec![id];
        let mut retired = Vec::new();
        while let Some(key) = stack.pop() {
            stack.extend(children.remove(&key).unwrap_or_default());
            if let Some(node) = nodes.remove(&key) {
                self.leave_radio(key, node.radio.as_ref());
                for l in &node.listeners {
                    l.removed.set(true)
                }
                retired.push(node);
            }
        }
        drop(nodes);
        self.pointers
            .borrow_mut()
            .retain(|_, s| s.busy || self.nodes.borrow().contains_key(&s.root));
        true
    }
    pub fn listen(
        &self,
        at: Element,
        kind: Kind,
        options: Options,
        callback: impl Fn(&Router, &Context<'_>) + 'static,
    ) -> Result<Token, Error> {
        let id = Token(unique());
        self.nodes
            .borrow_mut()
            .get_mut(&at)
            .ok_or(Error::Unmounted)?
            .listeners
            .push(Rc::new(Listener {
                removed: Cell::new(false),
                id,
                kind,
                options,
                callback: Rc::new(callback),
            }));
        Ok(id)
    }
    pub fn remove(&self, at: Element, id: Token) -> bool {
        let mut nodes = self.nodes.borrow_mut();
        let Some(n) = nodes.get_mut(&at) else {
            return false;
        };
        let Some(i) = n.listeners.iter().position(|l| l.id == id) else {
            return false;
        };
        let old = n.listeners.remove(i);
        old.removed.set(true);
        drop(nodes);
        drop(old);
        true
    }
    pub fn dispatch(&self, target: Element, event: &Event) -> Result<Outcome, Error> {
        self.dispatch_scoped(target, event, None, None)
    }
    fn dispatch_scoped(
        &self,
        target: Element,
        event: &Event,
        transfer_output: Option<&RefCell<Option<String>>>,
        drag_access: Option<&drag::DragAccess>,
    ) -> Result<Outcome, Error> {
        let mut path = vec![];
        let mut next = Some(target);
        {
            let nodes = self.nodes.borrow();
            while let Some(id) = next {
                path.push(id);
                next = nodes.get(&id).ok_or(Error::Unmounted)?.parent;
            }
        }
        if event.active.replace(true) {
            return Err(Error::Reentrant);
        }
        struct Reset<'a>(&'a Cell<bool>);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.set(false)
            }
        }
        let _guard = Reset(&event.active);
        let stopped = Cell::new(false);
        let immediate = Cell::new(false);
        for capture in [true, false] {
            for i in 0..path.len() {
                if stopped.get() {
                    break;
                }
                let at = path[if capture { path.len() - 1 - i } else { i }];
                if !capture && at != target && !event.bubbles {
                    break;
                }
                let phase = if at == target {
                    Phase::Target
                } else if capture {
                    Phase::Capture
                } else {
                    Phase::Bubble
                };
                // Keep the common single listener on the stack. Snapshot the
                // rest before invoking user code so nested dispatch can mutate the tree.
                let (first, rest) = {
                    let nodes = self.nodes.borrow();
                    let Some(n) = nodes.get(&at) else { continue };
                    let mut matching = n
                        .listeners
                        .iter()
                        .filter(|l| l.kind == event.kind && l.options.capture == capture)
                        .cloned();
                    let Some(first) = matching.next() else {
                        continue;
                    };
                    (first, matching.collect::<Vec<_>>())
                };
                for l in std::iter::once(first).chain(rest) {
                    if immediate.get() {
                        break;
                    }
                    if l.removed.get() {
                        continue;
                    }
                    if l.options.once {
                        self.remove(at, l.id);
                    }
                    (l.callback)(
                        self,
                        &Context {
                            event,
                            current_target: at,
                            phase,
                            path: &path,
                            current_index: if capture { path.len() - 1 - i } else { i },
                            transfer_output,
                            drag_access,
                            passive: l.options.passive,
                            stopped: &stopped,
                            immediate: &immediate,
                        },
                    );
                }
            }
        }
        Ok(Outcome {
            default_prevented: event.default_prevented(),
            target_alive: self.nodes.borrow().contains_key(&target),
        })
    }
    /// Set only on actual checkbox inputs, never from an ARIA role.
    pub fn set_checkbox(&self, at: Element, state: CheckboxState) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        self.leave_radio(at, node.radio.take().as_ref());
        node.checkbox = Some(state);
        Ok(())
    }
    pub fn checkbox(&self, at: Element) -> Option<CheckboxState> {
        self.nodes.borrow().get(&at)?.checkbox
    }
    fn leave_radio(&self, at: Element, group: Option<&Rc<str>>) {
        if let Some(group) = group {
            let mut selected = self.selected.borrow_mut();
            if selected.get(group) == Some(&at) {
                selected.remove(group);
            }
        }
    }
    /// Group identity includes tree and form owner. Unnamed radios use unique identities.
    pub fn set_radio(&self, at: Element, group: Rc<str>, checked: bool) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        self.leave_radio(at, node.radio.replace(group.clone()).as_ref());
        node.checkbox = None;
        if checked {
            self.selected.borrow_mut().insert(group, at);
        }
        Ok(())
    }
    pub fn radio_checked(&self, at: Element) -> Option<bool> {
        let nodes = self.nodes.borrow();
        let group = nodes.get(&at)?.radio.as_ref()?;
        Some(self.selected.borrow().get(group) == Some(&at))
    }
    fn notify_choice(&self, at: Element) {
        for kind in [Kind::Input, Kind::Change] {
            if !self.mounted(at) {
                break;
            }
            let notification =
                Event::new(kind, Data::Base, true, false).expect("choice notification");
            let _ = self.dispatch(at, &notification);
        }
    }
    /// Run HTML pre-activation before the capture phase. The native caller
    /// applies the model action only if this dispatch returns an eligible target.
    pub fn click(&self, at: Element, event: &Event) -> Result<Outcome, Error> {
        if event.kind() != Kind::Click {
            return Err(Error::WrongInterface);
        }
        let group = self.nodes.borrow().get(&at).and_then(|n| n.radio.clone());
        if let Some(group) = group {
            let old = self.selected.borrow().get(&group).copied();
            if old == Some(at) {
                return self.dispatch(at, event);
            }
            return self
                .activate(
                    at,
                    event,
                    || {
                        self.selected.borrow_mut().insert(group.clone(), at);
                        Box::new(move || {
                            self.leave_radio(at, Some(&group));
                            if let Some(previous) = old
                                && self
                                    .nodes
                                    .borrow()
                                    .get(&previous)
                                    .and_then(|n| n.radio.as_ref())
                                    == Some(&group)
                            {
                                self.selected.borrow_mut().insert(group, previous);
                            }
                        })
                    },
                    || self.notify_choice(at),
                )
                .map(|mut result| {
                    result.target_alive = self.mounted(at);
                    result
                });
        }
        let Some(old) = self.checkbox(at) else {
            return self.dispatch(at, event);
        };
        self.activate(
            at,
            event,
            || {
                self.set_checkbox(
                    at,
                    CheckboxState {
                        checked: !old.checked,
                        indeterminate: false,
                    },
                )
                .expect("mounted before activation");
                Box::new(move || {
                    let _ = self.set_checkbox(at, old);
                })
            },
            || self.notify_choice(at),
        )
        .map(|mut result| {
            result.target_alive = self.mounted(at);
            result
        })
    }
    /// Pre-activation returns a rollback closure. No native mutable borrow is held during listeners.
    pub fn activate<'a>(
        &self,
        target: Element,
        event: &Event,
        prepare: impl FnOnce() -> Box<dyn FnOnce() + 'a>,
        commit: impl FnOnce(),
    ) -> Result<Outcome, Error> {
        if !self.nodes.borrow().contains_key(&target) {
            return Err(Error::Unmounted);
        }
        if event.active.get() {
            return Err(Error::Reentrant);
        }
        let undo = prepare();
        let result = self.dispatch(target, event);
        if result
            .as_ref()
            .is_ok_and(|o| !o.default_prevented && o.target_alive)
        {
            commit()
        } else {
            undo()
        }
        result
    }
}
pub use ruvue_view::event_binding::{self, Binding, Call, Diagnostic, Guard, Handler, Native};
fn key_matches(filter: &str, key: &str) -> bool {
    match filter {
        "delete" => matches!(key, "Backspace" | "Delete"),
        "esc" => key == "Escape",
        "space" => key == " ",
        "up" => key == "ArrowUp",
        "down" => key == "ArrowDown",
        "left" => key == "ArrowLeft",
        "right" => key == "ArrowRight",
        _ => filter.replace('-', "").eq_ignore_ascii_case(key) || key == filter,
    }
}
fn modifiers(data: &Data) -> Modifiers {
    match data {
        Data::Pointer(p)
        | Data::Mouse(p)
        | Data::Wheel { mouse: p, .. }
        | Data::Drag { mouse: p, .. } => p.modifiers,
        Data::Keyboard(k) => k.modifiers,
        _ => Modifiers::default(),
    }
}
fn passes(c: &Context<'_>, b: &Binding) -> bool {
    let mods = modifiers(c.event.data());
    let mut key_filter = false;
    let mut matched = false;
    for guard in &b.guards {
        if let Guard::Key(name) = guard {
            key_filter = true;
            matched |= matches!(c.event.data(),Data::Keyboard(k) if key_matches(name,&k.key));
        }
    }
    if key_filter && !matched {
        return false;
    }
    for guard in &b.guards {
        let ok = match guard {
            Guard::Key(_) => true,
            Guard::SelfOnly => c.target() == c.current_target,
            Guard::Stop => {
                c.stop_propagation();
                true
            }
            Guard::Prevent => {
                c.prevent_default();
                true
            }
            Guard::Ctrl => mods.ctrl_key,
            Guard::Shift => mods.shift_key,
            Guard::Alt => mods.alt_key,
            Guard::Meta => mods.meta_key,
            Guard::Button(i) => {
                matches!(c.event.data(),Data::Pointer(p)|Data::Mouse(p)|Data::Wheel{mouse:p,..}|Data::Drag{mouse:p,..} if p.button==*i)
            }
            Guard::Exact => [
                (mods.ctrl_key, Guard::Ctrl),
                (mods.shift_key, Guard::Shift),
                (mods.alt_key, Guard::Alt),
                (mods.meta_key, Guard::Meta),
            ]
            .iter()
            .all(|(on, g)| !*on || b.guards.contains(g)),
        };
        if !ok {
            return false;
        }
    }
    true
}
/// Own one subscription per template site. The owner explicitly clears it on teardown.
#[derive(Default)]
pub struct Site(Option<(Element, Token)>);
impl Site {
    pub fn clear(&mut self, tree: &Router) -> bool {
        self.0.take().is_some_and(|(at, id)| tree.remove(at, id))
    }
    pub fn bind(
        &mut self,
        tree: &Router,
        at: Element,
        name: &str,
        handler: Handler,
        byte: usize,
        callback: impl Fn(&Router, &Context<'_>) + 'static,
    ) -> Result<(), Diagnostic> {
        self.clear(tree);
        let plan = event_binding::lower(name, handler, byte)?;
        self.install(tree, at, plan, callback)
            .map_err(|_| Diagnostic {
                byte,
                reason: "Unmounted event target",
            })
    }
    pub fn install(
        &mut self,
        tree: &Router,
        at: Element,
        plan: Native,
        callback: impl Fn(&Router, &Context<'_>) + 'static,
    ) -> Result<(), Error> {
        self.clear(tree);
        let Native { kind, binding } = plan;
        let options = Options {
            capture: binding.capture,
            once: binding.once,
            passive: binding.passive,
        };
        let id = tree.listen(at, kind, options, move |r, c| {
            if passes(c, &binding) {
                callback(r, c)
            }
        })?;
        self.0 = Some((at, id));
        Ok(())
    }
}
