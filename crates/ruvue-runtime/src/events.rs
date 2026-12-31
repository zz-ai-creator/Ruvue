//! Synchronous UI-thread event dispatch. No Scene references cross callbacks.
#[doc(hidden)]
pub use crate::scoped_thread_local;
pub mod dom;
mod event_target;
pub use event_target::{AbortController, AbortSignal, EventListener, EventName};
pub use ruvue_web::events::DomException;
pub use ruvue_web::events::Phase;
use ruvue_web::events::{Control, propagation};
mod clipboard;
mod drag;
pub use drag::{DataTransfer, DragSession, ScopedTransfer};
mod form;
pub use clipboard::{ClipboardAction, ClipboardDecision};
pub use form::FormData;
mod pointer;
mod touch;
pub use ruvue_web::events::{Flag, Kind};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};
pub use touch::{Touch, TouchData};
static NEXT: AtomicU64 = AtomicU64::new(1);
fn unique() -> u64 {
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
        .expect("identity space exhausted")
}
/// Never recycled, including across trees and remounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Element(std::num::NonZeroU64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token(u64);
impl Token {
    pub(crate) fn sequence(self) -> u64 {
        self.0
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Options {
    pub capture: bool,
    pub once: bool,
    pub passive: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Unmounted,
    Reentrant,
    InactivePointer,
    WrongInterface,
    InvalidFlags,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Modifiers {
    pub ctrl_key: bool,
    pub shift_key: bool,
    pub alt_key: bool,
    pub meta_key: bool,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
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
    #[serde(skip)]
    pub related_target: Option<Element>,
    pub client_x: f64,
    pub client_y: f64,
    pub button: i16,
    pub buttons: u16,
    #[serde(flatten)]
    pub modifiers: Modifiers,
}
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub key: String,
    pub code: String,
    pub location: u32,
    pub repeat: bool,
    pub is_composing: bool,
    #[serde(flatten)]
    pub modifiers: Modifiers,
}
impl Key {
    /// Infer only locations identified by a physical key code. Logical keys
    /// such as ArrowLeft can also come from an unmarked location.
    pub fn physical_location(code: &str) -> u32 {
        match code {
            "ShiftLeft" | "ControlLeft" | "AltLeft" | "MetaLeft" | "SuperLeft" => 1,
            "ShiftRight" | "ControlRight" | "AltRight" | "MetaRight" | "SuperRight" => 2,
            "Numpad0"
            | "Numpad1"
            | "Numpad2"
            | "Numpad3"
            | "Numpad4"
            | "Numpad5"
            | "Numpad6"
            | "Numpad7"
            | "Numpad8"
            | "Numpad9"
            | "NumpadAdd"
            | "NumpadBackspace"
            | "NumpadClear"
            | "NumpadClearEntry"
            | "NumpadComma"
            | "NumpadDecimal"
            | "NumpadDivide"
            | "NumpadEnter"
            | "NumpadEqual"
            | "NumpadHash"
            | "NumpadMemoryAdd"
            | "NumpadMemoryClear"
            | "NumpadMemoryRecall"
            | "NumpadMemoryStore"
            | "NumpadMemorySubtract"
            | "NumpadMultiply"
            | "NumpadParenLeft"
            | "NumpadParenRight"
            | "NumpadStar"
            | "NumpadSubtract" => 3,
            _ => 0,
        }
    }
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
    /// Editor value on a plain Event (commit, search or native search clear).
    TextCommit(String),
    /// Selected option value at dispatch. Both notifications use Event.
    SelectValue(String),
    Pointer(Pointer),
    Touch(Box<TouchData>),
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
#[derive(Default, Clone, Copy)]
pub struct EventInit {
    pub bubbles: bool,
    pub cancelable: bool,
    pub composed: bool,
}
struct NamedEvent {
    name: String,
    detail: Option<Box<dyn std::any::Any>>,
    composed: bool,
}
struct SelectRender {
    slots: std::sync::Arc<[usize]>,
    selection: usize,
    restored: std::cell::OnceCell<Data>,
}
pub struct Event {
    editor_value: Option<String>,
    select_render: Option<Box<SelectRender>>,
    identity: std::cell::OnceCell<u64>,
    named: Option<NamedEvent>,
    kind: Kind,
    data: Data,
    time: Instant,
    bubbles: bool,
    cancelable: bool,
    active: Cell<bool>,
    target: Cell<Option<Element>>,
    current: Cell<Option<(Element, Phase, bool)>>,
    stopped: Cell<bool>,
    immediate: Cell<bool>,
    prevented: Cell<bool>,
}
// Use the constructed interface, never a mutable JS prototype or a shared button field.
pub(crate) fn activates_on_dispatch(name: &str, interface: &str) -> bool {
    name == "click" && matches!(interface, "MouseEvent" | "PointerEvent")
}
impl Data {
    fn interface_name(&self) -> &'static str {
        match self {
            Data::Base | Data::SelectValue(_) | Data::TextCommit(_) => "Event",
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
            Data::Touch(_) => "TouchEvent",
            Data::Keyboard(_) => "KeyboardEvent",
            Data::Input { .. } => "InputEvent",
            Data::Focus { .. } => "FocusEvent",
        }
    }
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
        match &data {
            Data::SelectValue(_) if !matches!(kind, Kind::Input | Kind::Change) => {
                return Err(Error::WrongInterface);
            }
            Data::TextCommit(_) if !matches!(kind, Kind::Input | Kind::Change | Kind::Search) => {
                return Err(Error::WrongInterface);
            }
            _ => {}
        }
        let interface = data.interface_name();
        if !spec.core_payloads().contains(&interface) {
            return Err(Error::WrongInterface);
        }
        Ok(Self {
            identity: Default::default(),
            named: None,
            kind,
            data,
            time: Instant::now(),
            bubbles,
            cancelable,
            active: Cell::new(false),
            target: Cell::new(None),
            current: Cell::new(None),
            stopped: Cell::new(false),
            immediate: Cell::new(false),
            prevented: Cell::new(false),
            select_render: None,
            editor_value: None,
        })
    }
    /// Attach a display-safe editor snapshot before dispatching a native listener.
    #[doc(hidden)]
    pub fn with_editor_value(mut self, value: Option<String>) -> Self {
        self.editor_value = value;
        self
    }
    /// DOM CustomEvent. The payload stays on the dispatch thread.
    pub fn custom<T: 'static>(name: impl Into<String>, detail: T, init: EventInit) -> Self {
        Self::named(name.into(), Data::Base, Some(Box::new(detail)), init)
    }

    /// Construct an untrusted MouseEvent. Its type string and flags are user supplied.
    pub fn mouse_event(name: impl Into<String>, mouse: Pointer, init: EventInit) -> Self {
        Self::named(name.into(), Data::Mouse(mouse), None, init)
    }

    /// Construct an untrusted PointerEvent with DOM EventInit defaults.
    pub fn pointer_event(name: impl Into<String>, pointer: Pointer, init: EventInit) -> Self {
        Self::named(name.into(), Data::Pointer(pointer), None, init)
    }

    fn named(
        name: String,
        data: Data,
        detail: Option<Box<dyn std::any::Any>>,
        init: EventInit,
    ) -> Self {
        Self {
            kind: Kind::parse(&name).unwrap_or(Kind::Custom),
            identity: Default::default(),
            named: Some(NamedEvent {
                name,
                detail,
                composed: init.composed,
            }),
            data,
            time: Instant::now(),
            bubbles: init.bubbles,
            cancelable: init.cancelable,
            active: Cell::new(false),
            target: Cell::new(None),
            current: Cell::new(None),
            stopped: Cell::new(false),
            immediate: Cell::new(false),
            prevented: Cell::new(false),
            select_render: None,
            editor_value: None,
        }
    }
    pub fn event_type(&self) -> &str {
        self.named
            .as_ref()
            .map_or_else(|| self.kind.spec().name, |c| c.name.as_str())
    }
    pub fn detail<T: 'static>(&self) -> Option<&T> {
        self.named.as_ref()?.detail.as_ref()?.downcast_ref()
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    #[doc(hidden)]
    pub fn watch_select_render(
        &mut self,
        slots: impl Into<std::sync::Arc<[usize]>>,
        selection: usize,
    ) {
        if self.kind == Kind::Change && matches!(&self.data, Data::SelectValue(_)) {
            self.select_render = Some(Box::new(SelectRender {
                slots: slots.into(),
                selection,
                restored: Default::default(),
            }));
        }
    }
    pub fn data(&self) -> &Data {
        if let Some(render) = &self.select_render
            && let Some(value) = render.restored.get()
        {
            return value;
        }
        &self.data
    }
    /// The last dispatch target. An unsuccessful recursive dispatch cannot change it.
    pub fn target(&self) -> Option<Element> {
        self.target.get()
    }
    pub fn current_target(&self) -> Option<Element> {
        self.current.get().map(|c| c.0)
    }
    pub fn event_phase(&self) -> u8 {
        self.current.get().map_or(0, |c| c.1.number())
    }
    pub fn stop_propagation(&self) {
        self.control(Control::StopPropagation);
    }
    pub fn stop_immediate_propagation(&self) {
        self.control(Control::StopImmediatePropagation);
    }
    pub fn prevent_default(&self) {
        self.control(Control::PreventDefault);
    }
    #[inline]
    fn control(&self, action: Control) {
        let mask = action.effects(self.cancelable, self.in_passive_listener());
        if mask & Control::CANCELED != 0 {
            self.prevented.set(true);
        }
        if mask & Control::STOPPED != 0 {
            self.stopped.set(true);
        }
        if mask & Control::IMMEDIATE != 0 {
            self.immediate.set(true);
        }
    }
    fn in_passive_listener(&self) -> bool {
        self.current.get().is_some_and(|c| c.2)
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
        self.named
            .as_ref()
            .map_or_else(|| self.kind.spec().composed, |c| c.composed)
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
        self.phase.number()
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
    script_path: Option<&'a ScriptPath<'a>>,
    reaches_document: bool,
    first_listener: Option<Token>,
    transfer_output: Option<&'a RefCell<Option<String>>>,
    drag_access: Option<&'a drag::DragAccess<'a>>,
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
        self.event.stop_propagation()
    }
    pub fn stop_immediate_propagation(&self) {
        self.event.stop_immediate_propagation()
    }
    pub fn prevent_default(&self) {
        self.event.prevent_default()
    }
}
type Callback = Rc<dyn Fn(&Router, &Context<'_>)>;
struct Listener {
    signal: Option<std::rc::Weak<event_target::AbortState>>,
    removed: Cell<bool>,
    id: Token,
    kind: Kind,
    custom_name: Option<Box<str>>,
    options: Options,
    callback: Callback,
}
impl Listener {
    fn matches(&self, kind: Kind, name: &str, capture: bool) -> bool {
        self.kind == kind
            && self.options.capture == capture
            && self.custom_name.as_deref().is_none_or(|n| n == name)
    }
}
/// Live HTML checkbox properties, distinct from the bound application model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckboxState {
    pub checked: bool,
    pub indeterminate: bool,
}
impl CheckboxState {
    fn activated(self) -> Self {
        Self {
            checked: !self.checked,
            indeterminate: false,
        }
    }
}
type Selection = HashMap<Rc<str>, Element>;

/// Snapshot before dispatch. A click on an already selected radio still
/// dispatches click, but does not generate input or change.
enum ChoiceUndo {
    Checkbox(CheckboxState),
    Radio(Rc<str>, Option<Element>),
}
impl ChoiceUndo {
    fn snapshot(
        at: Element,
        nodes: &RefCell<HashMap<Element, Node>>,
        selected: &RefCell<Selection>,
    ) -> Option<Self> {
        let nodes = nodes.borrow();
        let node = nodes.get(&at)?;
        if let Some(group) = &node.radio {
            let old = selected.borrow().get(group).copied();
            return (old != Some(at)).then(|| Self::Radio(group.clone(), old));
        }
        node.checkbox.map(Self::Checkbox)
    }
    fn apply(
        &self,
        at: Element,
        nodes: &RefCell<HashMap<Element, Node>>,
        selected: &RefCell<Selection>,
    ) {
        match self {
            Self::Checkbox(old) => {
                nodes
                    .borrow_mut()
                    .get_mut(&at)
                    .expect("mounted before activation")
                    .checkbox = Some(old.activated())
            }
            Self::Radio(group, _) => {
                selected.borrow_mut().insert(group.clone(), at);
            }
        }
    }
    fn restore(
        self,
        at: Element,
        nodes: &RefCell<HashMap<Element, Node>>,
        selected: &RefCell<Selection>,
    ) {
        match self {
            Self::Checkbox(old) => {
                if let Some(node) = nodes.borrow_mut().get_mut(&at)
                    && node.checkbox.is_some()
                {
                    node.checkbox = Some(old);
                }
            }
            Self::Radio(_, old) => {
                // HTML canceled activation compares both live memberships. The
                // target and its former peer may have moved together or apart.
                let nodes = nodes.borrow();
                let Some(group) = nodes.get(&at).and_then(|n| n.radio.as_ref()) else {
                    return;
                };
                let mut selected = selected.borrow_mut();
                if let Some(previous) = old
                    && nodes.get(&previous).and_then(|n| n.radio.as_ref()) == Some(group)
                {
                    selected.insert(group.clone(), previous);
                } else if selected.get(group) == Some(&at) {
                    selected.remove(group);
                }
            }
        }
    }
}
struct Node {
    instance: Option<std::num::NonZeroU64>,
    parent: Option<Element>,
    properties: Rc<NodeProperties>,
}

// Every logical element has an identity and parent. Only a subset have an
// id, listeners, scrolling or native controls. Share an immutable empty
// record per router until the first write to one of these fields.
#[derive(Clone, Default)]
struct NodeProperties {
    // Keep these flags in the property's padding instead of paying for
    // another aligned word in every node table entry.
    disabled_control: bool,
    detached: bool,
    scroll: [f64; 2],
    id: Option<String>,
    radio: Option<Rc<str>>,
    checkbox: Option<CheckboxState>,
    choice_value: Option<Box<str>>,
    listeners: Vec<Rc<Listener>>,
}
impl std::ops::Deref for Node {
    type Target = NodeProperties;
    fn deref(&self) -> &Self::Target {
        &self.properties
    }
}
impl std::ops::DerefMut for Node {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Rc::make_mut(&mut self.properties)
    }
}
// The logical path is frozen for a dispatch, but projected ids and mount
// references may change between listeners. Nested dispatch gets its own cache.
struct ScriptPath<'a> {
    revision: &'a Cell<u64>,
    encoded: RefCell<Option<(u64, String)>>,
}

#[derive(Clone, Copy, PartialEq)]
enum DisabledBoundary {
    // dispatchEvent uses the full path, even on a disabled target.
    Dispatch,
    // HTMLElement.click() checks only the recipient.
    Target,
    // User activation and compatibility mouse buttons stop before a disabled control.
    Path,
}

#[derive(Default)]
pub struct Router {
    empty_properties: Rc<NodeProperties>,
    disabled_properties: std::cell::OnceCell<Rc<NodeProperties>>,
    // Separate listener lists above the element path. They are not layout nodes
    // and must never affect element queries, hit testing or logical ancestry.
    environment: Cell<Option<[Element; 2]>>,
    clicking: RefCell<std::collections::HashSet<Element>>,
    path_revision: Cell<u64>,
    origin: std::cell::OnceCell<Instant>,
    constructing: RefCell<std::collections::HashSet<Element>>,
    selected: Rc<RefCell<Selection>>,
    pointers: RefCell<HashMap<i32, pointer::Stream>>,
    nodes: Rc<RefCell<HashMap<Element, Node>>>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub default_prevented: bool,
    pub target_alive: bool,
}
impl Router {
    #[doc(hidden)]
    pub fn environment_target(&self, window: bool) -> Element {
        self.environment_targets()[usize::from(window)]
    }
    fn environment_targets(&self) -> [Element; 2] {
        self.environment.get().unwrap_or_else(|| {
            let targets = [self.mount(None).unwrap(), self.mount(None).unwrap()];
            self.environment.set(Some(targets));
            targets
        })
    }
    // Global targets belong to the router for its lifetime. They are
    // appended by dispatch, never inserted into a mounted element subtree.
    fn is_environment_target(&self, id: Element) -> bool {
        self.environment
            .get()
            .is_some_and(|targets| targets.contains(&id))
    }
    /// Nearest common inclusive ancestor of two still-mounted event targets.
    pub fn common_target(&self, a: Element, b: Element) -> Option<Element> {
        let nodes = self.nodes.borrow();
        // Both cursors walk both parent chains. Switching heads at the
        // root cancels the depth difference without allocating a path.
        let (mut left, mut right) = (Some(a), Some(b));
        while left != right {
            left = match left {
                Some(id) => nodes.get(&id)?.parent,
                None => Some(b),
            };
            right = match right {
                Some(id) => nodes.get(&id)?.parent,
                None => Some(a),
            };
        }
        left.filter(|id| nodes.contains_key(id))
    }
    /// A worker may finish an isolated notification only when nobody else
    /// can observe the callback's propagation or cancellation decision.
    #[doc(hidden)]
    pub fn only_listener(&self, ctx: &Context<'_>) -> bool {
        // A once listener was removed before its invocation. Counting the
        // remaining listeners would mistake its successor for this callback.
        let Some(current) = ctx.first_listener else {
            return false;
        };
        let nodes = self.nodes.borrow();
        ctx.composed_path()
            .iter()
            .chain(self.environment.get().iter().flatten().take(
                ruvue_web::events::environment_len(ctx.reaches_document, ctx.event.event_type()),
            ))
            .filter_map(|key| nodes.get(key))
            .flat_map(|node| node.listeners.iter())
            .all(|l| l.id == current || l.removed.get() || l.kind != ctx.event.kind())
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
            if node.detached || self.environment.get().is_some_and(|env| at == env[1]) {
                return false;
            }
            cursor = node.parent;
        }
        self.environment
            .get()
            .iter()
            .flatten()
            .enumerate()
            .any(|(index, key)| {
                nodes.get(key).is_some_and(|node| {
                    node.listeners.iter().any(|l| {
                        !l.removed.get()
                            && kinds.contains(&l.kind)
                            && index < ruvue_web::events::environment_len(true, l.kind.spec().name)
                    })
                })
            })
    }
    /// Sever the edge to the still-mounted parent before terminal events.
    /// Listeners and descendant links remain valid until unmount.
    #[doc(hidden)]
    pub fn detach_branch(&self, at: Element, removed: &std::collections::HashSet<Element>) {
        if self.is_environment_target(at) {
            return;
        }
        let mut nodes = self.nodes.borrow_mut();
        let mut root = at;
        while let Some(node) = nodes.get_mut(&root) {
            match node.parent {
                Some(parent) if removed.contains(&parent) => root = parent,
                _ => {
                    node.parent = None;
                    node.detached = true;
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
        self.project_fields(ctx, out, include_path, false);
    }
    #[doc(hidden)]
    pub fn project_script_listener(
        &self,
        ctx: &Context<'_>,
        out: &mut Vec<crate::Value>,
        include_path: bool,
    ) {
        self.project_fields(ctx, out, include_path, true);
    }
    fn project_fields(
        &self,
        ctx: &Context<'_>,
        out: &mut Vec<crate::Value>,
        include_path: bool,
        element_references: bool,
    ) {
        use crate::Value as V;
        let event = ctx.event;
        let origin = *self.origin.get_or_init(Instant::now);
        let phase = f64::from(ctx.phase.number());
        let nodes = self.nodes.borrow();
        let id = |key: &Element| {
            nodes
                .get(key)
                .and_then(|n| n.id.as_deref())
                .unwrap_or_default()
        };
        let fields = [
            V::String(event.event_type().into()),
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
            if element_references
                && let Some(cache) = ctx.script_path
                && std::ptr::eq(cache.revision, &self.path_revision)
            {
                let revision = cache.revision.get();
                let mut entry = cache.encoded.borrow_mut();
                if entry.as_ref().is_none_or(|(seen, _)| *seen != revision) {
                    let ids = PathValues(ctx.path.iter().map(id));
                    let keys =
                        PathValues(ctx.path.iter().map(|key| {
                            nodes.get(key).and_then(|node| node.instance).map(MountKey)
                        }));
                    // Connectivity belongs to the frozen path, not the live
                    // tree. A nested dispatch builds a separate path and cache.
                    let encoded = if ctx.reaches_document {
                        serde_json::to_string(&(ids, keys))
                    } else {
                        serde_json::to_string(&(ids, keys, false))
                    }
                    .expect("event path");
                    *entry = Some((revision, encoded));
                }
                let (_, columns) = entry.as_ref().unwrap();
                // Prepend the current index to [ids, keys, ...]. Copy the
                // already escaped bytes directly, including the closing ']'.
                let mut encoded = String::with_capacity(columns.len() + 22);
                use std::fmt::Write;
                write!(&mut encoded, "[{},", ctx.current_index).unwrap();
                encoded.push_str(&columns[1..]);
                out.push(V::String(encoded));
                return;
            }
            let ids = PathValues(ctx.path.iter().map(id));
            let path = if element_references {
                let keys = PathValues(
                    ctx.path
                        .iter()
                        .map(|key| nodes.get(key).and_then(|node| node.instance).map(MountKey)),
                );
                if ctx.reaches_document {
                    serde_json::to_string(&(ctx.current_index, ids, keys))
                } else {
                    serde_json::to_string(&(ctx.current_index, ids, keys, false))
                }
            } else {
                serde_json::to_string(&(ctx.current_index, ids))
            }
            .expect("event path ids");
            out.push(V::String(path));
        }
    }
    /// Change the parent for future dispatches without replacing listeners.
    pub fn reparent(&self, id: Element, parent: Option<Element>) -> Result<(), Error> {
        if self.is_environment_target(id) || parent.is_some_and(|p| self.is_environment_target(p)) {
            return Err(Error::WrongInterface);
        }
        let mut nodes = self.nodes.borrow_mut();
        let mut cursor = parent;
        while let Some(p) = cursor {
            let node = nodes.get(&p).ok_or(Error::Unmounted)?;
            if p == id || node.detached {
                return Err(Error::Unmounted);
            }
            cursor = node.parent;
        }
        nodes
            .get_mut(&id)
            .filter(|n| !n.detached)
            .ok_or(Error::Unmounted)?
            .parent = parent;
        Ok(())
    }

    pub fn mount(&self, parent: Option<Element>) -> Result<Element, Error> {
        if parent.is_some_and(|p| self.is_environment_target(p)) {
            return Err(Error::WrongInterface);
        }
        self.origin.get_or_init(Instant::now);
        let mut nodes = self.nodes.borrow_mut();
        if parent.is_some_and(|p| !nodes.contains_key(&p)) {
            return Err(Error::Unmounted);
        }
        // NEXT starts at one and checked_add refuses wraparound.
        let id = Element(std::num::NonZeroU64::new(unique()).unwrap());
        nodes.insert(
            id,
            Node {
                instance: None,
                parent,
                properties: self.empty_properties.clone(),
            },
        );
        Ok(id)
    }
    /// The authored element id. An anonymous element has an empty id.
    /// HTML disabled controls stop user clicks before capture and bubbling.
    pub fn set_disabled_control(&self, at: Element, disabled: bool) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        // Every mount synchronizes this flag. Avoid splitting the shared
        // record for a no-op or for an otherwise empty disabled control.
        if node.disabled_control == disabled {
            return Ok(());
        }
        if Rc::ptr_eq(&node.properties, &self.empty_properties) {
            node.properties = self
                .disabled_properties
                .get_or_init(|| {
                    Rc::new(NodeProperties {
                        disabled_control: true,
                        ..Default::default()
                    })
                })
                .clone();
        } else if self
            .disabled_properties
            .get()
            .is_some_and(|p| Rc::ptr_eq(&node.properties, p))
        {
            node.properties = self.empty_properties.clone();
        } else {
            node.disabled_control = disabled;
        }
        Ok(())
    }
    #[doc(hidden)]
    pub fn set_instance(&self, at: Element, instance: u64) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        let next = std::num::NonZeroU64::new(instance);
        if node.instance != next {
            node.instance = next;
            self.invalidate_path();
        }
        Ok(())
    }
    fn invalidate_path(&self) {
        self.path_revision
            .set(self.path_revision.get().wrapping_add(1));
    }
    pub fn set_id(&self, at: Element, id: Option<&str>) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        if node.id.as_deref() != id {
            node.id = id.map(str::to_owned);
            self.invalidate_path();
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
        if self.is_environment_target(id) {
            return false;
        }
        let mut nodes = self.nodes.borrow_mut();
        if !nodes.contains_key(&id) {
            return false;
        }
        self.invalidate_path();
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
    pub fn listen<'a>(
        &self,
        at: Element,
        name: impl Into<EventName<'a>>,
        options: Options,
        callback: impl Fn(&Router, &Context<'_>) + 'static,
    ) -> Result<Token, Error> {
        self.listen_bound(at, name.into(), options, None, callback)
    }
    /// A surviving script registration keeps its VM key across handle changes.
    /// Install a fresh record so in-flight snapshots cannot revive the old one.
    pub(crate) fn listen_bound(
        &self,
        at: Element,
        EventName(kind, custom): EventName<'_>,
        options: Options,
        previous: Option<Token>,
        callback: impl Fn(&Router, &Context<'_>) + 'static,
    ) -> Result<Token, Error> {
        self.insert_listener(
            at,
            (kind, custom.map(Into::into)),
            options,
            Rc::new(callback),
            None,
            previous,
        )
    }
    fn insert_listener(
        &self,
        at: Element,
        (kind, custom_name): (Kind, Option<Box<str>>),
        options: Options,
        callback: Callback,
        signal: Option<&AbortSignal>,
        previous: Option<Token>,
    ) -> Result<Token, Error> {
        if kind == Kind::Custom && custom_name.is_none() {
            return Err(Error::WrongInterface);
        }
        let id = previous.unwrap_or_else(|| Token(unique()));
        self.nodes
            .borrow_mut()
            .get_mut(&at)
            .ok_or(Error::Unmounted)?
            .listeners
            .push(Rc::new(Listener {
                signal: signal.map(|s| Rc::downgrade(&s.0)),
                removed: Cell::new(false),
                id,
                kind,
                custom_name,
                options,
                callback,
            }));
        Ok(id)
    }
    pub fn remove(&self, at: Element, id: Token) -> bool {
        Self::remove_from(&self.nodes, at, id)
    }
    fn remove_from(nodes: &RefCell<HashMap<Element, Node>>, at: Element, id: Token) -> bool {
        Self::take_listener(nodes, at, id).is_some()
    }
    fn take_listener(
        nodes: &RefCell<HashMap<Element, Node>>,
        at: Element,
        id: Token,
    ) -> Option<Rc<Listener>> {
        let mut nodes = nodes.borrow_mut();
        let n = nodes.get_mut(&at)?;
        let i = n.listeners.iter().position(|l| l.id == id)?;
        let old = n.listeners.remove(i);
        old.removed.set(true);
        Some(old)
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
        self.dispatch_path(
            target,
            event,
            transfer_output,
            drag_access,
            DisabledBoundary::Dispatch,
        )
    }
    fn dispatch_path(
        &self,
        target: Element,
        event: &Event,
        transfer_output: Option<&RefCell<Option<String>>>,
        drag_access: Option<&drag::DragAccess>,
        boundary: DisabledBoundary,
    ) -> Result<Outcome, Error> {
        // Reject redispatch even if the active listener removed its target.
        // No user code runs between this check and marking the event active.
        if event.active.get() {
            return Err(Error::Reentrant);
        }
        // Each dispatch owns its snapshot, including when a listener dispatches
        // another event. Only deep trees need heap storage.
        let mut local = [target; 32];
        let mut depth = 0;
        let mut spill = Vec::new();
        let mut next = Some(target);
        let mut connected = true;
        let mut has_listeners = false;
        let mut capture_len = 0;
        {
            let nodes = self.nodes.borrow();
            while let Some(id) = next {
                let node = nodes.get(&id).ok_or(Error::Unmounted)?;
                if node.detached {
                    connected = false;
                }
                if node.disabled_control
                    && (boundary == DisabledBoundary::Path
                        || (depth == 0 && boundary == DisabledBoundary::Target))
                {
                    if depth == 0 {
                        // Suppressing a compatibility mouse event does not cancel
                        // the pointer default or request a fallback activation.
                        let activation = !matches!(event.kind(), Kind::Mousedown | Kind::Mouseup);
                        return Ok(Outcome {
                            default_prevented: activation || event.default_prevented(),
                            target_alive: true,
                        });
                    }
                    break;
                }
                // Only the initial empty capture prefix is stable. Once a callback
                // runs, it may register listeners even on an initially empty node.
                // Avoid a pre-scan of large listener lists.
                match node.listeners.as_slice() {
                    [] => {}
                    [one] if !one.options.capture => has_listeners = true,
                    _ => {
                        has_listeners = true;
                        capture_len = depth + 1;
                    }
                }
                if depth < local.len() {
                    local[depth] = id;
                } else {
                    if depth == local.len() {
                        spill.reserve(local.len() * 2);
                        spill.extend_from_slice(&local);
                    }
                    spill.push(id);
                }
                depth += 1;
                next = node.parent;
                // Explicit global targets already belong to the snapshot. Never
                // append the implicit element-to-document path a second time.
                if next.is_none()
                    && let Some([document, window]) = self.environment.get()
                    && (id == document || id == window)
                {
                    next = (id == document
                        && ruvue_web::events::environment_len(connected, event.event_type()) == 2)
                        .then_some(window);
                    connected = false;
                }
            }
        }
        let path = if depth <= local.len() {
            &local[..depth]
        } else {
            &spill[..]
        };
        event.active.set(true);
        event.target.set(Some(target));
        struct Reset<'a>(&'a Event);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.current.set(None);
                self.0.stopped.set(false);
                self.0.immediate.set(false);
                self.0.active.set(false);
            }
        }
        let _guard = Reset(event);
        // No callback can add a listener until the first callback runs.
        // Still validate the path, disabled boundary and reentrancy above.
        if !has_listeners && (self.environment.get().is_none() || !connected || next.is_some()) {
            return Ok(Outcome {
                default_prevented: event.default_prevented(),
                target_alive: true,
            });
        }
        let script_path = ScriptPath {
            revision: &self.path_revision,
            encoded: RefCell::new(None),
        };
        let script_path = (path.len() > 1).then_some(&script_path);
        let mut first_invocation = true;
        // A disabled ancestor can truncate a user event before the document.
        let reaches_document = connected && next.is_none();
        let count = ruvue_web::events::environment_len(reaches_document, event.event_type());
        let len = path.len() + count;
        // A global capture listener can add the first element capture listener.
        // Keep all bubble steps even when the document has no listeners yet.
        let skip = if count != 0 && self.environment.get().is_some() {
            0
        } else {
            len - capture_len
        };
        for (index, capture, phase) in propagation(len, event.bubbles).skip(skip) {
            // A target listener can install the first Document subscription.
            // Keep the path fixed but resolve that listener registry lazily.
            let (at, i) = if index < path.len() {
                (path[index], index)
            } else {
                let Some(targets) = self.environment.get() else {
                    continue;
                };
                (targets[index - path.len()], path.len() - 1)
            };
            if event.stopped.get() {
                break;
            }
            // Keep the common single listener on the stack. Snapshot the
            // rest before invoking user code so nested dispatch can mutate the tree.
            let (first, rest) = {
                let nodes = self.nodes.borrow();
                let Some(n) = nodes.get(&at) else { continue };
                let mut matching = n
                    .listeners
                    .iter()
                    .filter(|l| l.matches(event.kind, event.event_type(), capture))
                    .cloned();
                let Some(first) = matching.next() else {
                    continue;
                };
                (first, matching.collect::<Vec<_>>())
            };
            for l in std::iter::once(first).chain(rest) {
                if event.immediate.get() {
                    break;
                }
                if l.removed.get() {
                    continue;
                }
                if l.options.once {
                    self.remove(at, l.id);
                }
                event.current.set(Some((at, phase, l.options.passive)));
                (l.callback)(
                    self,
                    &Context {
                        event,
                        current_target: at,
                        phase,
                        path,
                        // The element projection stays target-to-root. Script
                        // adapters supply their own Document and Window objects.
                        current_index: i,
                        script_path,
                        reaches_document,
                        first_listener: std::mem::take(&mut first_invocation).then_some(l.id),
                        transfer_output,
                        drag_access,
                    },
                );
                event.current.set(None);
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
    #[doc(hidden)]
    pub fn set_choice_value(&self, at: Element, value: &str) -> Result<(), Error> {
        let mut nodes = self.nodes.borrow_mut();
        let node = nodes.get_mut(&at).ok_or(Error::Unmounted)?;
        if node.choice_value.as_deref() != Some(value) {
            node.choice_value = Some(value.into());
        }
        Ok(())
    }
    pub fn choice_value(&self, at: Element) -> Option<String> {
        self.nodes
            .borrow()
            .get(&at)?
            .choice_value
            .as_deref()
            .map(str::to_owned)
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
        // Click handlers may have registered observers during pre-activation.
        // Only skip the pair when neither dispatch can invoke user code.
        let kinds = [Kind::Input, Kind::Change];
        if !self.listens_on_path(at, &kinds) {
            return;
        }
        for kind in kinds {
            if !self.mounted(at) {
                break;
            }
            let notification =
                Event::new(kind, Data::Base, true, false).expect("choice notification");
            let _ = self.dispatch(at, &notification);
        }
    }
    /// Dispatch the compatibility mouse event at the resolved pointer target.
    /// Programmatic dispatch and pointer events use the ordinary full path.
    #[doc(hidden)]
    pub fn mouse_button(&self, at: Element, event: &Event) -> Result<Outcome, Error> {
        if !matches!(event.kind(), Kind::Mousedown | Kind::Mouseup) {
            return Err(Error::WrongInterface);
        }
        self.dispatch_path(at, event, None, None, DisabledBoundary::Path)
    }
    /// Dispatch a user double-click with the same boundary as the primary click.
    pub fn double_click(&self, at: Element, event: &Event) -> Result<Outcome, Error> {
        if event.kind() != Kind::Dblclick {
            return Err(Error::WrongInterface);
        }
        self.dispatch_path(at, event, None, None, DisabledBoundary::Path)
    }
    /// Resolve a template action without taking a mutable component borrow.
    pub fn apply_template_action(
        &self,
        ctx: &Context<'_>,
        action: &str,
        activate: impl FnOnce(),
    ) -> bool {
        match event_binding::template_click(action, ctx.event.default_prevented()) {
            Some(false) => true,
            Some(true) => {
                let _ = self.click_then(ctx.current_target, activate);
                true
            }
            None => ctx.apply_controls(action),
        }
    }
    /// Dispatch the untrusted PointerEvent for a template click() call.
    /// The guard is per element and independent from real pointer sequences.
    pub fn click_current(&self, at: Element) -> Result<(), Error> {
        self.click_then(at, || {})
    }

    /// Run host activation after an uncanceled click on a live target, with
    /// the element's click-in-progress guard covering the default action.
    #[doc(hidden)]
    pub fn click_then(&self, at: Element, activate: impl FnOnce()) -> Result<(), Error> {
        struct Guard<'a>(&'a Router, Element);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.clicking.borrow_mut().remove(&self.1);
            }
        }
        if !self.clicking.borrow_mut().insert(at) {
            return Ok(());
        }
        let _guard = Guard(self, at);
        let event = Event::new(
            Kind::Click,
            Data::Pointer(Pointer {
                pointer_id: -1,
                width: 1.,
                height: 1.,
                ..Default::default()
            }),
            true,
            true,
        )?;
        let result = self.click_with_boundary(at, &event, DisabledBoundary::Target)?;
        if result.target_alive && !result.default_prevented {
            activate();
        }
        Ok(())
    }
    /// Run HTML pre-activation before the capture phase. The native caller
    /// applies the model action only if this dispatch returns an eligible target.
    pub fn click(&self, at: Element, event: &Event) -> Result<Outcome, Error> {
        self.click_with_boundary(at, event, DisabledBoundary::Path)
    }

    fn click_with_boundary(
        &self,
        at: Element,
        event: &Event,
        boundary: DisabledBoundary,
    ) -> Result<Outcome, Error> {
        if event.kind() != Kind::Click {
            return Err(Error::WrongInterface);
        }
        let Some(old) = ChoiceUndo::snapshot(at, &self.nodes, &self.selected) else {
            return self.dispatch_path(at, event, None, None, boundary);
        };
        self.activate_with_boundary(
            boundary,
            at,
            event,
            || {
                old.apply(at, &self.nodes, &self.selected);
                move || old.restore(at, &self.nodes, &self.selected)
            },
            || self.notify_choice(at),
        )
        .map(|mut result| {
            result.target_alive = self.mounted(at);
            result
        })
    }
    /// Pre-activation returns a rollback closure. No native mutable borrow is held during listeners.
    pub fn activate<Undo: FnOnce()>(
        &self,
        target: Element,
        event: &Event,
        prepare: impl FnOnce() -> Undo,
        commit: impl FnOnce(),
    ) -> Result<Outcome, Error> {
        let boundary = if event.kind() == Kind::Click {
            DisabledBoundary::Path
        } else {
            DisabledBoundary::Dispatch
        };
        self.activate_with_boundary(boundary, target, event, prepare, commit)
    }

    fn activate_with_boundary<Undo: FnOnce()>(
        &self,
        boundary: DisabledBoundary,
        target: Element,
        event: &Event,
        prepare: impl FnOnce() -> Undo,
        commit: impl FnOnce(),
    ) -> Result<Outcome, Error> {
        let disabled = self
            .nodes
            .borrow()
            .get(&target)
            .ok_or(Error::Unmounted)?
            .disabled_control;
        if event.active.get() {
            return Err(Error::Reentrant);
        }
        if disabled && event.kind() == Kind::Click && boundary != DisabledBoundary::Dispatch {
            return Ok(Outcome {
                default_prevented: true,
                target_alive: true,
            });
        }
        // A listener can unwind through dispatch. Never leave provisional
        // checkbox or radio state visible to a later activation.
        struct Rollback<F: FnOnce()>(Option<F>);
        impl<F: FnOnce()> Drop for Rollback<F> {
            fn drop(&mut self) {
                if let Some(undo) = self.0.take() {
                    undo();
                }
            }
        }
        let mut rollback = Rollback(Some(prepare()));
        let result = self.dispatch_path(target, event, None, None, boundary);
        if result
            .as_ref()
            .is_ok_and(|o| !o.default_prevented && o.target_alive)
        {
            rollback.0 = None;
            commit();
        }
        result
    }
}
pub use ruvue_view::event_binding::{self, Binding, Call, Diagnostic, Guard, Handler, Native};
// Vue withKeys compares the hyphenated KeyboardEvent.key both directly and
// through its aliases. Preserve word boundaries instead of stripping dashes.
fn key_matches(filter: &str, key: &str) -> bool {
    let alias = match filter {
        "delete" => "backspace",
        "esc" => "escape",
        "space" => " ",
        "up" => "arrow-up",
        "down" => "arrow-down",
        "left" => "arrow-left",
        "right" => "arrow-right",
        _ => "",
    };
    if !key.is_ascii() {
        // Non-ASCII key modifiers are single characters. Unicode case
        // conversion may expand a character and must compare the whole key.
        return key.to_lowercase() == filter;
    }
    let matches = |name: &str| {
        let mut expected = name.bytes();
        let mut word = false;
        for byte in key.bytes() {
            if word && byte.is_ascii_uppercase() && expected.next() != Some(b'-') {
                return false;
            }
            if expected.next() != Some(byte.to_ascii_lowercase()) {
                return false;
            }
            word = byte.is_ascii_alphanumeric() || byte == b'_';
        }
        expected.next().is_none()
    };
    matches(filter) || (!alias.is_empty() && matches(alias))
}
fn modifiers(data: &Data) -> Modifiers {
    match data {
        Data::Pointer(p)
        | Data::Mouse(p)
        | Data::Wheel { mouse: p, .. }
        | Data::Drag { mouse: p, .. } => p.modifiers,
        Data::Keyboard(k) => k.modifiers,
        Data::Touch(t) => t.modifiers,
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
mod script_site;
pub(crate) use script_site::ScriptListeners;
pub use script_site::{ScriptChoice, ScriptGuards, ScriptSite};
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
        let Native {
            kind,
            binding,
            custom_name,
        } = plan;
        let options = Options {
            capture: binding.capture,
            once: binding.once,
            passive: binding.passive,
        };
        let id = tree.insert_listener(
            at,
            (kind, custom_name),
            options,
            Rc::new(move |r, c| {
                if passes(c, &binding) {
                    callback(r, c)
                }
            }),
            None,
            None,
        )?;
        self.0 = Some((at, id));
        Ok(())
    }
}

// Stream both path columns into the JSON serializer without materializing arrays.
struct PathValues<I>(I);

impl<I> serde::Serialize for PathValues<I>
where
    I: Iterator + Clone,
    I::Item: serde::Serialize,
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.clone())
    }
}

// JavaScript numbers cannot represent all mount identities exactly.
struct MountKey(std::num::NonZeroU64);

impl serde::Serialize for MountKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

#[cfg(test)]
mod node_storage_tests {
    use super::*;

    #[test]
    fn disabled_flags_share_without_reconnecting_a_detached_target() {
        let router = Router::default();
        let first = router.mount(None).unwrap();
        let second = router.mount(None).unwrap();
        let shared =
            |at, record: &Rc<_>| Rc::ptr_eq(&router.nodes.borrow()[&at].properties, record);
        router.set_instance(first, u64::MAX).unwrap();
        router.set_disabled_control(first, false).unwrap();
        assert!(shared(first, &router.empty_properties));
        for at in [first, second] {
            router.set_disabled_control(at, true).unwrap();
        }
        let disabled = router.disabled_properties.get().unwrap();
        assert!(shared(first, disabled) && shared(second, disabled));
        router.set_disabled_control(second, false).unwrap();
        assert!(shared(second, &router.empty_properties));
        router.detach_branch(first, &[first].into_iter().collect());
        router.set_disabled_control(first, false).unwrap();
        assert!(!shared(first, &router.empty_properties));
        assert_eq!(router.reparent(first, None), Err(Error::Unmounted));
        let nodes = router.nodes.borrow();
        assert_eq!(nodes[&first].instance.unwrap().get(), u64::MAX);
        assert!(nodes[&first].detached && !nodes[&first].disabled_control);
        assert!(!nodes[&second].detached && !nodes[&second].disabled_control);
    }

    #[test]
    fn disabling_a_listener_target_preserves_registration_and_order() {
        let router = Router::default();
        let at = router.mount(None).unwrap();
        router.set_disabled_control(at, true).unwrap();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let listen = |index| {
            let log = calls.clone();
            router
                .listen(at, Kind::Click, Options::default(), move |_, _| {
                    log.borrow_mut().push(index)
                })
                .unwrap()
        };
        let token = listen(1);
        listen(2);
        let click =
            || Event::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap();
        router.click(at, &click()).unwrap();
        assert!(calls.borrow().is_empty());
        router.dispatch(at, &click()).unwrap();
        router.set_disabled_control(at, false).unwrap();
        assert!(router.remove(at, token));
        router.click(at, &click()).unwrap();
        assert_eq!(*calls.borrow(), [1, 2, 2]);
        assert!(router.unmount(at));
        assert_eq!(router.set_disabled_control(at, true), Err(Error::Unmounted));
    }

    #[test]
    fn shared_empty_nodes_split_on_first_write_without_affecting_other_targets() {
        let router = Router::default();
        let parent = router.mount(None).unwrap();
        let first = router.mount(Some(parent)).unwrap();
        let second = router.mount(Some(parent)).unwrap();
        router.set_instance(first, 123).unwrap();
        router.set_id(first, None).unwrap();
        let shared = |at| {
            Rc::ptr_eq(
                &router.nodes.borrow()[&at].properties,
                &router.empty_properties,
            )
        };
        assert!(shared(first) && shared(second));
        router.set_id(first, Some("first")).unwrap();
        router.set_scroll_offset(first, [1., 2.]);
        router.set_choice_value(first, "value").unwrap();
        router.set_radio(first, "group".into(), true).unwrap();
        assert!(!shared(first));
        assert!(shared(second));
        assert_eq!(router.id(second).as_deref(), Some(""));
        assert_eq!(router.scroll_offset(second), Some([0., 0.]));
        assert_eq!(router.choice_value(second), None);
        assert_eq!(router.radio_checked(second), None);
        let token = router
            .listen(second, Kind::Click, Options::default(), |_, _| {})
            .unwrap();
        assert!(router.listens_on_path(second, &[Kind::Click]));
        assert!(!router.listens_on_path(first, &[Kind::Click]));
        assert!(router.remove(second, token));
        assert!(shared(parent));
        assert!(router.unmount(parent));
        assert!(!router.mounted(first) && !router.mounted(second));
    }
}
