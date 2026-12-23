//! Synchronous UI-thread event dispatch. No Scene references cross callbacks.
#[doc(hidden)]
pub use crate::scoped_thread_local;
pub mod dom;
mod event_target;
pub use event_target::{AbortController, AbortSignal, EventListener, EventName};
pub use ruvue_web::events::Phase;
use ruvue_web::events::propagation;
mod clipboard;
mod drag;
pub use drag::{DataTransfer, DragSession, ScopedTransfer};
mod form;
pub use clipboard::{ClipboardAction, ClipboardDecision};
pub use form::FormData;
mod pointer;
pub use ruvue_web::events::{Flag, Kind};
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
    pub repeat: bool,
    pub is_composing: bool,
    #[serde(flatten)]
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
    /// Editor value on a plain Event (commit, search or native search clear).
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
#[derive(Default, Clone, Copy)]
pub struct EventInit {
    pub bubbles: bool,
    pub cancelable: bool,
    pub composed: bool,
}
struct Custom {
    name: String,
    detail: Box<dyn std::any::Any>,
    composed: bool,
}
struct SelectRender {
    slots: std::sync::Arc<[usize]>,
    selection: usize,
    restored: std::cell::OnceCell<Data>,
}
pub struct Event {
    select_render: Option<Box<SelectRender>>,
    identity: std::cell::OnceCell<u64>,
    custom: Option<Custom>,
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
            Data::TextCommit(_) if matches!(kind, Kind::Input | Kind::Change | Kind::Search) => {
                "Event"
            }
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
            identity: Default::default(),
            custom: None,
            kind,
            data,
            time: Instant::now(),
            bubbles,
            cancelable,
            active: Cell::new(false),
            prevented: Cell::new(false),
            select_render: None,
        })
    }
    /// DOM CustomEvent. The payload stays on the dispatch thread.
    pub fn custom<T: 'static>(name: impl Into<String>, detail: T, init: EventInit) -> Self {
        let name = name.into();
        Self {
            kind: Kind::parse(&name).unwrap_or(Kind::Custom),
            identity: Default::default(),
            custom: Some(Custom {
                name,
                detail: Box::new(detail),
                composed: init.composed,
            }),
            data: Data::Base,
            time: Instant::now(),
            bubbles: init.bubbles,
            cancelable: init.cancelable,
            active: Cell::new(false),
            prevented: Cell::new(false),
            select_render: None,
        }
    }
    pub fn event_type(&self) -> &str {
        self.custom
            .as_ref()
            .map_or_else(|| self.kind.spec().name, |c| c.name.as_str())
    }
    pub fn detail<T: 'static>(&self) -> Option<&T> {
        self.custom.as_ref()?.detail.downcast_ref()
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
        self.custom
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
    signal: Option<std::rc::Weak<event_target::AbortState>>,
    removed: Cell<bool>,
    id: Token,
    kind: Kind,
    custom_name: Option<Box<str>>,
    options: Options,
    callback: Callback,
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
            Self::Radio(group, old) => {
                let mut selected = selected.borrow_mut();
                if selected.get(&group) == Some(&at) {
                    selected.remove(&group);
                }
                if let Some(previous) = old
                    && nodes.borrow().get(&previous).and_then(|n| n.radio.as_ref()) == Some(&group)
                {
                    selected.insert(group, previous);
                }
            }
        }
    }
}
struct Node {
    instance: Option<std::num::NonZeroU64>,
    disabled_control: bool,
    detached: bool,
    scroll: [f64; 2],
    id: Option<String>,
    radio: Option<Rc<str>>,
    checkbox: Option<CheckboxState>,
    choice_value: Option<Box<str>>,
    parent: Option<Element>,
    listeners: Vec<Rc<Listener>>,
}
// The logical path is frozen for a dispatch, but projected ids and mount
// references may change between listeners. Nested dispatch gets its own cache.
struct ScriptPath<'a> {
    revision: &'a Cell<u64>,
    encoded: RefCell<Option<(u64, String)>>,
}

#[derive(Clone, Copy, PartialEq)]
enum ClickBoundary {
    // dispatchEvent uses the full path, even on a disabled target.
    Dispatch,
    // HTMLElement.click() checks only the recipient.
    Target,
    // Pointer and keyboard activation stop before a disabled control.
    Path,
}

#[derive(Default)]
pub struct Router {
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
        let targets = self.environment.get().unwrap_or_else(|| {
            let targets = [self.mount(None).unwrap(), self.mount(None).unwrap()];
            self.environment.set(Some(targets));
            targets
        });
        targets[usize::from(window)]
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
            if node.detached {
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
                instance: None,
                disabled_control: false,
                detached: false,
                scroll: [0.; 2],
                parent,
                id: None,
                checkbox: None,
                choice_value: None,
                radio: None,
                listeners: Vec::new(),
            },
        );
        Ok(id)
    }
    /// The authored element id. An anonymous element has an empty id.
    /// HTML disabled controls stop user clicks before capture and bubbling.
    pub fn set_disabled_control(&self, at: Element, disabled: bool) -> Result<(), Error> {
        self.nodes
            .borrow_mut()
            .get_mut(&at)
            .ok_or(Error::Unmounted)?
            .disabled_control = disabled;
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
    pub fn listen(
        &self,
        at: Element,
        kind: Kind,
        options: Options,
        callback: impl Fn(&Router, &Context<'_>) + 'static,
    ) -> Result<Token, Error> {
        self.insert_listener(at, kind, options, Rc::new(callback), None, None)
    }
    fn insert_listener(
        &self,
        at: Element,
        kind: Kind,
        options: Options,
        callback: Callback,
        signal: Option<&AbortSignal>,
        custom_name: Option<Box<str>>,
    ) -> Result<Token, Error> {
        if kind == Kind::Custom && custom_name.is_none() {
            return Err(Error::WrongInterface);
        }
        let id = Token(unique());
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
            ClickBoundary::Dispatch,
        )
    }
    fn dispatch_path(
        &self,
        target: Element,
        event: &Event,
        transfer_output: Option<&RefCell<Option<String>>>,
        drag_access: Option<&drag::DragAccess>,
        boundary: ClickBoundary,
    ) -> Result<Outcome, Error> {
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
                    && (boundary == ClickBoundary::Path
                        || (depth == 0 && boundary == ClickBoundary::Target))
                {
                    if depth == 0 {
                        return Ok(Outcome {
                            default_prevented: true,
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
            }
        }
        let path = if depth <= local.len() {
            &local[..depth]
        } else {
            &spill[..]
        };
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
        // No callback can add a listener until the first callback runs.
        // Still validate the path, disabled boundary and reentrancy above.
        if !has_listeners && (self.environment.get().is_none() || !connected || next.is_some()) {
            return Ok(Outcome {
                default_prevented: event.default_prevented(),
                target_alive: true,
            });
        }
        let stopped = Cell::new(false);
        let immediate = Cell::new(false);
        let script_path = ScriptPath {
            revision: &self.path_revision,
            encoded: RefCell::new(None),
        };
        let script_path = (path.len() > 1).then_some(&script_path);
        let mut first_invocation = true;
        // A disabled ancestor can truncate a click before the document.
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
            if stopped.get() {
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
                    .filter(|l| {
                        l.kind == event.kind
                            && l.options.capture == capture
                            && l.custom_name
                                .as_deref()
                                .is_none_or(|n| n == event.event_type())
                    })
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
                        path,
                        // The element projection stays target-to-root. Script
                        // adapters supply their own Document and Window objects.
                        current_index: i,
                        script_path,
                        reaches_document,
                        first_listener: std::mem::take(&mut first_invocation).then_some(l.id),
                        transfer_output,
                        drag_access,
                        passive: l.options.passive,
                        stopped: &stopped,
                        immediate: &immediate,
                    },
                );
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
    /// Dispatch a user double-click with the same boundary as the primary click.
    pub fn double_click(&self, at: Element, event: &Event) -> Result<Outcome, Error> {
        if event.kind() != Kind::Dblclick {
            return Err(Error::WrongInterface);
        }
        self.dispatch_path(at, event, None, None, ClickBoundary::Path)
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

    fn click_then(&self, at: Element, activate: impl FnOnce()) -> Result<(), Error> {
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
        let result = self.click_with_boundary(at, &event, ClickBoundary::Target)?;
        if result.target_alive && !result.default_prevented {
            activate();
        }
        Ok(())
    }
    /// Run HTML pre-activation before the capture phase. The native caller
    /// applies the model action only if this dispatch returns an eligible target.
    pub fn click(&self, at: Element, event: &Event) -> Result<Outcome, Error> {
        self.click_with_boundary(at, event, ClickBoundary::Path)
    }

    fn click_with_boundary(
        &self,
        at: Element,
        event: &Event,
        boundary: ClickBoundary,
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
            ClickBoundary::Path
        } else {
            ClickBoundary::Dispatch
        };
        self.activate_with_boundary(boundary, target, event, prepare, commit)
    }

    fn activate_with_boundary<Undo: FnOnce()>(
        &self,
        boundary: ClickBoundary,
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
        if disabled && event.kind() == Kind::Click {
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
mod script_site;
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
