//! Owned event handles for synchronous Rust component listeners.
use super::{Context, Control, Data, Element, Key, Phase, Pointer, Router};
use std::{
    cell::{Cell, RefCell},
    ops::Deref,
    rc::Rc,
    time::Instant,
};

/// Names available to task-aware Rust templates. Explicit local names win.
pub mod prelude {
    pub use super::CustomEvent;
    pub use crate::app::{WebElement, WebError};
    pub use crate::events::EventInit;
}

/// A string-valued custom event for a Rust template listener. Dispatch
/// consumes this description and creates one untrusted event in the router.
pub struct CustomEvent {
    pub(crate) name: String,
    pub(crate) detail: String,
    pub(crate) init: super::EventInit,
}
impl CustomEvent {
    pub fn new(name: impl Into<String>, detail: String, init: super::EventInit) -> Self {
        Self {
            name: name.into(),
            detail,
            init,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvironmentTarget {
    Document,
    Window,
}

#[derive(Debug, Clone)]
pub struct Target {
    environment: Option<EnvironmentTarget>,
    instance: Option<std::num::NonZeroU64>,
    pub element: Element,
    pub id: String,
    pub value: Option<String>,
    /// HTML input.type for native checkbox and radio controls.
    pub r#type: Option<&'static str>,
    pub checked: Option<bool>,
    pub indeterminate: Option<bool>,
}

impl Target {
    pub fn is_document(&self) -> bool {
        self.environment == Some(EnvironmentTarget::Document)
    }
    pub fn is_window(&self) -> bool {
        self.environment == Some(EnvironmentTarget::Window)
    }
    /// Resolve a borrowed path or payload target during its synchronous listener.
    /// Never resolve a retained target against another dispatch's document.
    pub fn as_element(&self) -> Option<crate::app::WebElement> {
        let instance = self.instance?;
        CURRENT.with(|slot| {
            let current = slot.borrow();
            // A nested frame may resolve only its own worker reply channel.
            let event = current.last()?;
            let path = event.composed_path();
            // Only accept references borrowed directly from this dispatch.
            // A retained clone may have the same instance in a different document.
            let payload_target = match &event.0.frame.payload {
                Payload::Focus(t) | Payload::Submit(t) | Payload::Toggle(_, _, t) => t.as_ref(),
                _ => None,
            };
            let touch_target = matches!(&event.0.frame.payload, Payload::Touch(data)
                if data.touches.iter().chain(&data.target_touches).chain(&data.changed_touches)
                    .any(|t| std::ptr::eq(self, &t.target)));
            if path.is_empty()
                || (!path.as_ptr_range().contains(&(self as *const Self))
                    && !touch_target
                    && !payload_target.is_some_and(|target| std::ptr::eq(self, target)))
            {
                return None;
            }
            crate::worker::listener_element(instance.get(), event.identity())
        })
    }
}

enum Payload {
    Custom(String),
    None,
    Pointer,
    Touch(Box<super::TouchData<Target>>),
    Focus(Option<Target>),
    Composition(String),
    Wheel([f64; 3], super::DeltaMode),
    Submit(Option<Target>),
    Toggle(super::ToggleState, super::ToggleState, Option<Target>),
    Animation(String, f64, String),
    Transition(String, f64, String),
    Form(Vec<(String, String)>),
    Clipboard(Vec<(String, String)>, bool),
    Drag(Option<Box<super::drag::DragFrame>>),
}
#[doc(hidden)]
pub struct Frame {
    pub(crate) editor_slots: Option<(u64, usize, Option<usize>)>,
    pub(crate) render_slots: Option<(std::sync::Arc<[usize]>, usize)>,
    pub(crate) identity: u64,
    payload: Payload,
    path: Vec<Target>,
    current: usize,
    name: String,
    phase: Phase,
    time: f64,
    bubbles: bool,
    cancelable: bool,
    composed: bool,
    trusted: bool,
    passive: bool,
    initial: bool,
    input: Option<(Option<String>, String, bool)>,
    pointer: Option<Pointer>,
    key: Option<Key>,
}
#[derive(Default)]
#[doc(hidden)]
pub struct Decision {
    pub(crate) selection: Option<String>,
    drag: Option<super::drag::DragChanges>,
    form: Option<Vec<(String, String)>>,
    clipboard: Option<String>,
    effects: u8,
}
impl Decision {
    pub fn apply(&self, c: &Context<'_>) {
        if let Some(value) = &self.selection
            && let Some(render) = &c.event.select_render
        {
            let _ = render.restored.set(Data::SelectValue(value.clone()));
        }
        if let (Some(changes), Some(transfer)) = (&self.drag, c.data_transfer()) {
            transfer.apply(changes);
        }
        if let Some(text) = &self.clipboard {
            c.set_clipboard_text(text.clone());
        }
        if let (Some(entries), Data::FormData(form)) = (&self.form, c.event.data()) {
            form.replace_entries(entries.clone())
        }
        if self.effects & Control::CANCELED != 0 {
            c.prevent_default()
        }
        if self.effects & Control::IMMEDIATE != 0 {
            c.stop_immediate_propagation()
        } else if self.effects & Control::STOPPED != 0 {
            c.stop_propagation()
        }
    }
}
impl Router {
    #[doc(hidden)]
    pub fn listener_frame(&self, c: &Context<'_>) -> Frame {
        let e = c.event;
        // The path is fixed before the first listener can register another.
        // A connected Rust frame includes the global targets even when their
        // listener registries were empty on entry.
        let count = ruvue_web::events::environment_len(c.reaches_document, e.event_type());
        let globals = if count == 0 {
            self.environment.get()
        } else {
            Some(self.environment_targets())
        };
        let reference = |el: Element| {
            let environment = match globals {
                Some([doc, _]) if el == doc => Some(EnvironmentTarget::Document),
                Some([_, win]) if el == win => Some(EnvironmentTarget::Window),
                _ => None,
            };
            if environment.is_some() {
                return Target {
                    environment,
                    element: el,
                    instance: None,
                    id: String::new(),
                    value: None,
                    r#type: None,
                    checked: None,
                    indeterminate: None,
                };
            }
            // Only the path is frozen. Read each live node once per listener,
            // so changes from earlier callbacks remain observable.
            let nodes = self.nodes.borrow();
            let node = nodes.get(&el);
            let checkbox = node.and_then(|n| n.checkbox);
            let radio = node
                .and_then(|n| n.radio.as_ref())
                .map(|group| self.selected.borrow().get(group) == Some(&el));
            let choice_value = || {
                node.and_then(|n| n.choice_value.as_deref())
                    .map(str::to_owned)
            };
            Target {
                environment,
                instance: node.and_then(|n| n.instance),
                element: el,
                id: node.and_then(|n| n.id.clone()).unwrap_or_default(),
                value: if el == c.target() {
                    e.editor_value.clone().or_else(choice_value)
                } else {
                    choice_value()
                },
                r#type: checkbox
                    .map(|_| "checkbox")
                    .or_else(|| radio.map(|_| "radio")),
                checked: checkbox.map(|s| s.checked).or(radio),
                indeterminate: checkbox.map(|s| s.indeterminate),
            }
        };
        // The script projection keeps global objects separate. Owned Rust
        // frames need those targets in their own snapshot as well.
        let mut path = Vec::with_capacity(c.path.len() + count);
        path.extend(c.path.iter().copied().map(reference));
        let mut current = c.current_index;
        if let Some(targets) = globals {
            for target in targets.into_iter().take(count) {
                if target == c.current_target {
                    current = path.len();
                }
                path.push(reference(target));
            }
        }
        let (mut input, mut pointer, mut key) = (None, None, None);
        match e.data() {
            Data::Input {
                target_value,
                data,
                input_type,
                is_composing,
            } => {
                path[0].value = target_value.as_deref().map(str::to_owned);
                input = Some((data.clone(), input_type.clone(), *is_composing));
            }
            Data::TextCommit(v) | Data::SelectValue(v) => path[0].value = Some(v.clone()),
            Data::Mouse(p)
            | Data::Pointer(p)
            | Data::Wheel { mouse: p, .. }
            | Data::Drag { mouse: p, .. } => pointer = Some(*p),
            Data::Keyboard(k) => key = Some(k.clone()),
            _ => {}
        }
        let payload = match e.data() {
            Data::Base => e
                .detail::<String>()
                .cloned()
                .map_or(Payload::None, Payload::Custom),
            Data::Pointer(_) => Payload::Pointer,
            Data::Touch(t) => Payload::Touch(Box::new(t.project(reference))),
            Data::Focus { related_target } => Payload::Focus(related_target.map(reference)),
            Data::Composition(text) => Payload::Composition(text.clone()),
            Data::Wheel { delta, mode, .. } => Payload::Wheel(*delta, *mode),
            Data::Submit { submitter } => Payload::Submit(submitter.map(reference)),
            Data::Toggle {
                old_state,
                new_state,
                source,
            } => Payload::Toggle(*old_state, *new_state, source.map(reference)),
            Data::Animation {
                animation_name,
                elapsed_time,
                pseudo_element,
            } => Payload::Animation(
                animation_name.clone(),
                *elapsed_time,
                pseudo_element.clone(),
            ),
            Data::Transition {
                property_name,
                elapsed_time,
                pseudo_element,
            } => Payload::Transition(property_name.clone(), *elapsed_time, pseudo_element.clone()),
            Data::FormData(form) => Payload::Form(form.entries()),
            Data::Clipboard(t) => {
                Payload::Clipboard(t.strings.clone(), c.transfer_output.is_some())
            }
            Data::Drag { .. } => Payload::Drag(c.data_transfer().map(|d| Box::new(d.frame()))),
            _ => Payload::None,
        };
        Frame {
            editor_slots: None,
            render_slots: e
                .select_render
                .as_ref()
                .filter(|r| r.restored.get().is_none() && c.current_target == c.target())
                .map(|r| (r.slots.clone(), r.selection)),
            identity: *e.identity.get_or_init(super::unique),
            payload,
            path,
            current,
            name: e.event_type().into(),
            phase: c.phase,
            time: e
                .time_stamp()
                .saturating_duration_since(*self.origin.get_or_init(Instant::now))
                .as_secs_f64()
                * 1000.,
            bubbles: e.bubbles(),
            cancelable: e.cancelable(),
            composed: e.composed(),
            trusted: e.is_trusted(),
            passive: c.event.in_passive_listener(),
            initial: e.default_prevented(),
            input,
            pointer,
            key,
        }
    }
}
type Dispatch = crate::ListenerDispatch<crate::native_view::NativeView>;
struct State {
    dispatches: RefCell<std::collections::VecDeque<Dispatch>>,
    frame: Frame,
    active: Cell<bool>,
    decision: RefCell<Decision>,
    form: Option<super::FormData>,
}
#[derive(Clone)]
pub struct Event(Rc<State>);
thread_local! {static CURRENT:RefCell<Vec<Event>>=const{RefCell::new(Vec::new())};}
struct Scope(Event);
impl Drop for Scope {
    fn drop(&mut self) {
        self.0.0.active.set(false);
        let pending = self.0.0.dispatches.take();
        CURRENT.with(|s| s.borrow_mut().pop());
        drop(pending);
    }
}
impl Frame {
    /// Track explicit live properties of the dispatch target. Only the host
    /// knows which scalar bindings belong to this mounted editor.
    #[doc(hidden)]
    pub fn watch_editor(&mut self, target: u64, value: usize, now: Option<usize>) {
        self.editor_slots = Some((target, value, now));
    }

    // Only terminal click and input notifications can enter the ordered worker queue.
    pub(crate) fn notification_bytes(&self) -> Option<usize> {
        if !matches!(
            (self.name.as_str(), &self.payload),
            ("click", Payload::Pointer | Payload::None) | ("input", Payload::None)
        ) {
            return None;
        }
        Some(
            std::mem::size_of::<Self>()
                + self.name.capacity()
                + self.input.as_ref().map_or(0, |(data, kind, _)| {
                    kind.capacity() + data.as_ref().map_or(0, String::capacity)
                })
                + self.path.capacity() * std::mem::size_of::<Target>()
                + self
                    .path
                    .iter()
                    .map(|t| t.id.capacity() + t.value.as_ref().map_or(0, String::capacity))
                    .sum::<usize>(),
        )
    }

    pub(crate) fn run(
        self,
        callback: impl FnOnce() -> crate::Result<()>,
    ) -> crate::Result<Decision> {
        let event = Event(Rc::new(State {
            dispatches: RefCell::default(),
            form: if let Payload::Form(entries) = &self.payload {
                let data = super::FormData::default();
                data.replace_entries(entries.clone());
                Some(data)
            } else {
                None
            },
            frame: self,
            active: Cell::new(true),
            decision: RefCell::default(),
        }));
        CURRENT.with(|s| {
            let mut stack = s.borrow_mut();
            if stack
                .iter()
                .any(|active| active.identity() == event.identity())
            {
                return Err(crate::Error::Busy);
            }
            stack.push(event.clone());
            Ok(())
        })?;
        let scope = Scope(event);
        callback()?;
        let mut reply = scope.0.0.decision.take();
        reply.form = scope.0.0.form.as_ref().map(super::FormData::entries);
        if let Payload::Drag(Some(d)) = &scope.0.0.frame.payload {
            reply.drag = Some(d.finish());
        }
        Ok(reply)
    }
}
impl Event {
    #[doc(hidden)]
    pub(crate) fn enqueue_dispatch(&self, dispatch: Dispatch) -> crate::Result<()> {
        let mut queue = self.0.dispatches.borrow_mut();
        if queue.len() >= crate::MAX_EVENTS {
            return Err(crate::Error::Busy);
        }
        queue.push_back(dispatch);
        Ok(())
    }
    pub(crate) fn take_dispatch(&self) -> Option<Dispatch> {
        self.0.dispatches.borrow_mut().pop_front()
    }
    #[doc(hidden)]
    pub fn current() -> crate::Result<Self> {
        CURRENT.with(|s| s.borrow().last().cloned().ok_or(crate::Error::Closed))
    }
    /// An emitted event must belong to this synchronous invocation.
    #[doc(hidden)]
    pub fn forward(&self) -> crate::Result<String> {
        if Rc::ptr_eq(&Self::current()?.0, &self.0) {
            Ok(String::new())
        } else {
            Err(crate::Error::Closed)
        }
    }
    /// Copy the common standard fields for later inspection, never the control channel.
    pub fn snapshot(&self) -> Option<super::EventSnapshot> {
        let frame = &self.0.frame;
        if !self.0.active.get()
            || frame.current >= frame.path.len()
            || (frame.phase == Phase::Target) != (frame.current == 0)
            || !frame.time.is_finite()
            || frame.time < 0.
            || (self.default_prevented() && !frame.cancelable)
        {
            return None;
        }
        Some(super::EventSnapshot {
            kind: super::Kind::parse(&frame.name)?,
            phase: frame.phase,
            time_stamp: frame.time,
            bubbles: frame.bubbles,
            cancelable: frame.cancelable,
            default_prevented: self.default_prevented(),
            is_trusted: frame.trusted,
            composed: frame.composed,
            path: super::EventPath {
                ids: frame.path.iter().map(|target| target.id.clone()).collect(),
                current: frame.current,
            },
        })
    }
    /// CustomEvent string detail. Ordinary events have no custom payload.
    pub fn detail(&self) -> &str {
        if let Payload::Custom(value) = &self.0.frame.payload {
            value
        } else {
            ""
        }
    }
    pub fn event_type(&self) -> &str {
        &self.0.frame.name
    }
    pub(crate) fn identity(&self) -> u64 {
        self.0.frame.identity
    }
    pub fn same_event(&self, other: &Self) -> bool {
        self.0.frame.identity == other.0.frame.identity
    }
    pub fn target(&self) -> &Target {
        &self.0.frame.path[0]
    }
    pub fn current_target(&self) -> Option<&Target> {
        self.0
            .active
            .get()
            .then(|| &self.0.frame.path[self.0.frame.current])
    }
    pub fn composed_path(&self) -> &[Target] {
        if self.0.active.get() {
            &self.0.frame.path
        } else {
            &[]
        }
    }
    pub fn event_phase(&self) -> u8 {
        if !self.0.active.get() {
            return 0;
        }
        self.0.frame.phase.number()
    }
    pub fn time_stamp(&self) -> f64 {
        self.0.frame.time
    }
    pub fn is_trusted(&self) -> bool {
        self.0.frame.trusted
    }
    pub fn bubbles(&self) -> bool {
        self.0.frame.bubbles
    }
    pub fn cancelable(&self) -> bool {
        self.0.frame.cancelable
    }
    pub fn composed(&self) -> bool {
        self.0.frame.composed
    }
    pub fn default_prevented(&self) -> bool {
        self.0.frame.initial || self.0.decision.borrow().effects & Control::CANCELED != 0
    }
    fn update(&self, f: impl FnOnce(&mut Decision)) {
        if self.0.active.get() {
            f(&mut self.0.decision.borrow_mut());
        }
    }
    fn control(&self, action: Control) {
        let effects = action.effects(self.cancelable(), self.0.frame.passive);
        if effects != 0 {
            self.update(|d| d.effects |= effects);
        }
    }
    pub fn prevent_default(&self) {
        self.control(Control::PreventDefault);
    }
    pub fn stop_propagation(&self) {
        self.control(Control::StopPropagation);
    }
    pub fn stop_immediate_propagation(&self) {
        self.control(Control::StopImmediatePropagation);
    }
}
macro_rules! typed {
    ($name:ident,$field:ident $(,$pattern:pat)?) => {
        #[derive(Clone)]
        pub struct $name(Event);
        impl Deref for $name {
            type Target = Event;
            fn deref(&self) -> &Event {
                &self.0
            }
        }
        impl $name {
            #[doc(hidden)]
            pub fn current() -> crate::Result<Self> {
                let e = Event::current()?;
                if !typed!(@check e,$field $(,$pattern)?) {
                    return Err(crate::Error::Type(format!(
                        "{} is not {}",
                        e.event_type(),
                        stringify!($name)
                    )));
                }
                Ok(Self(e))
            }
        }
    };
    (@check $e:ident,payload,$p:pat)=>{matches!($e.0.frame.payload,$p)};
    (@check $e:ident,$field:ident)=>{$e.0.frame.$field.is_some()};
}
typed!(InputEvent, input);
typed!(PointerEvent, payload, Payload::Pointer);
typed!(TouchEvent, payload, Payload::Touch(..));
impl TouchEvent {
    pub fn touch(&self) -> &super::TouchData<Target> {
        let Payload::Touch(data) = &self.0.0.frame.payload else {
            unreachable!()
        };
        data
    }
    pub fn touches(&self) -> &[super::Touch<Target>] {
        &self.touch().touches
    }
    pub fn target_touches(&self) -> &[super::Touch<Target>] {
        &self.touch().target_touches
    }
    pub fn changed_touches(&self) -> &[super::Touch<Target>] {
        &self.touch().changed_touches
    }
}
typed!(MouseEvent, pointer);
typed!(KeyboardEvent, key);
impl InputEvent {
    pub fn data(&self) -> Option<&str> {
        self.0.0.frame.input.as_ref().unwrap().0.as_deref()
    }
    pub fn input_type(&self) -> &str {
        &self.0.0.frame.input.as_ref().unwrap().1
    }
    pub fn is_composing(&self) -> bool {
        self.0.0.frame.input.as_ref().unwrap().2
    }
}
impl KeyboardEvent {
    pub fn keyboard(&self) -> &Key {
        self.0.0.frame.key.as_ref().unwrap()
    }
}
impl PointerEvent {
    pub fn pointer(&self) -> &Pointer {
        self.0.0.frame.pointer.as_ref().unwrap()
    }
}
impl MouseEvent {
    pub fn mouse(&self) -> &Pointer {
        self.0.0.frame.pointer.as_ref().unwrap()
    }
}

typed!(WheelEvent, payload, Payload::Wheel(..));
typed!(CompositionEvent, payload, Payload::Composition(..));
typed!(FocusEvent, payload, Payload::Focus(..));
typed!(SubmitEvent, payload, Payload::Submit(..));
typed!(ToggleEvent, payload, Payload::Toggle(..));
typed!(AnimationEvent, payload, Payload::Animation(..));
typed!(TransitionEvent, payload, Payload::Transition(..));
typed!(ClipboardEvent, payload, Payload::Clipboard(..));
typed!(DragEvent, payload, Payload::Drag(..));

impl WheelEvent {
    pub fn delta(&self) -> [f64; 3] {
        let Payload::Wheel(d, ..) = self.0.0.frame.payload else {
            unreachable!()
        };
        d
    }
    pub fn delta_mode(&self) -> super::DeltaMode {
        let Payload::Wheel(_, mode) = self.0.0.frame.payload else {
            unreachable!()
        };
        mode
    }
}
impl CompositionEvent {
    pub fn data(&self) -> &str {
        let Payload::Composition(d) = &self.0.0.frame.payload else {
            unreachable!()
        };
        d
    }
}
impl FocusEvent {
    pub fn related_target(&self) -> Option<&Target> {
        let Payload::Focus(t) = &self.0.0.frame.payload else {
            unreachable!()
        };
        t.as_ref()
    }
}
impl SubmitEvent {
    pub fn submitter(&self) -> Option<&Target> {
        let Payload::Submit(t) = &self.0.0.frame.payload else {
            unreachable!()
        };
        t.as_ref()
    }
}
impl ToggleEvent {
    pub fn old_state(&self) -> super::ToggleState {
        let Payload::Toggle(old, ..) = self.0.0.frame.payload else {
            unreachable!()
        };
        old
    }
    pub fn new_state(&self) -> super::ToggleState {
        let Payload::Toggle(_, new, _) = self.0.0.frame.payload else {
            unreachable!()
        };
        new
    }
    pub fn source(&self) -> Option<&Target> {
        let Payload::Toggle(_, _, t) = &self.0.0.frame.payload else {
            unreachable!()
        };
        t.as_ref()
    }
}
typed!(FormDataEvent, payload, Payload::Form(..));
impl FormDataEvent {
    pub fn form_data(&self) -> &super::FormData {
        self.0.0.form.as_ref().unwrap()
    }
}
impl ClipboardEvent {
    pub fn set_text(&self, text: impl Into<String>) -> bool {
        if !self.0.0.active.get()
            || !matches!(self.event_type(), "copy" | "cut")
            || !matches!(self.0.0.frame.payload, Payload::Clipboard(_, true))
        {
            return false;
        }
        let text = text.into();
        self.update(|d| d.clipboard = Some(text));
        true
    }
    pub fn get_data(&self, ty: &str) -> Option<&str> {
        if !self.0.0.active.get() {
            return None;
        }
        let ty = if ty.eq_ignore_ascii_case("text") {
            "text/plain"
        } else {
            ty
        };
        let Payload::Clipboard(t, _) = &self.0.0.frame.payload else {
            unreachable!()
        };
        t.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(ty))
            .map(|(_, s)| s.as_str())
    }
}
impl DragEvent {
    fn transfer<T: Default>(&self, f: impl FnOnce(super::ScopedTransfer<'_>) -> T) -> T {
        if self.0.0.active.get()
            && let Payload::Drag(Some(d)) = &self.0.0.frame.payload
        {
            return d.with(f);
        }
        T::default()
    }
    pub fn get_data(&self, name: &str) -> String {
        self.transfer(|t| t.get_data(name))
    }
    pub fn types(&self) -> Vec<String> {
        self.transfer(|t| t.types())
    }
    pub fn set_data(&self, name: &str, value: impl Into<String>) -> bool {
        self.transfer(|t| t.set_data(name, value))
    }
    pub fn clear_data(&self, name: Option<&str>) -> bool {
        self.transfer(|t| t.clear_data(name))
    }
    pub fn effect_allowed(&self) -> &'static str {
        self.transfer(|t| t.effect_allowed())
    }
    pub fn set_effect_allowed(&self, name: &str) -> bool {
        self.transfer(|t| t.set_effect_allowed(name))
    }
    pub fn drop_effect(&self) -> &'static str {
        self.transfer(|t| t.drop_effect())
    }
    pub fn set_drop_effect(&self, name: &str) -> bool {
        self.transfer(|t| t.set_drop_effect(name))
    }
}
macro_rules! motion {
    ($ty:ident,$variant:ident,$name:ident) => {
        impl $ty {
            fn fields(&self) -> (&str, f64, &str) {
                let Payload::$variant(name, time, pseudo) = &self.0.0.frame.payload else {
                    unreachable!()
                };
                (name, *time, pseudo)
            }
            pub fn $name(&self) -> &str {
                self.fields().0
            }
            pub fn elapsed_time(&self) -> f64 {
                self.fields().1
            }
            pub fn pseudo_element(&self) -> &str {
                self.fields().2
            }
        }
    };
}
motion!(AnimationEvent, Animation, animation_name);
motion!(TransitionEvent, Transition, property_name);
#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{Event as KernelEvent, Kind, Options};
    #[test]
    fn listener_frames_refresh_node_fields_without_mutating_prior_snapshots() {
        let router = Router::default();
        let parent = router.mount(None).unwrap();
        let child = router.mount(Some(parent)).unwrap();
        router.set_id(child, Some("initial")).unwrap();
        router.set_choice_value(child, "old").unwrap();
        router.set_radio(child, "choices".into(), true).unwrap();
        let frames = Rc::new(RefCell::new(Vec::new()));
        let first = frames.clone();
        router
            .listen(child, Kind::Click, Options::default(), move |r, c| {
                first.borrow_mut().push(r.listener_frame(c));
                r.set_id(child, Some("updated")).unwrap();
                r.set_choice_value(child, "new").unwrap();
                r.set_checkbox(
                    child,
                    super::super::CheckboxState {
                        checked: false,
                        indeterminate: true,
                    },
                )
                .unwrap();
            })
            .unwrap();
        let second = frames.clone();
        router
            .listen(parent, Kind::Click, Options::default(), move |r, c| {
                second.borrow_mut().push(r.listener_frame(c));
            })
            .unwrap();
        let event = KernelEvent::custom(
            "click",
            (),
            super::super::EventInit {
                bubbles: true,
                ..Default::default()
            },
        );
        router.dispatch_event(child, &event).unwrap();
        let frames = frames.borrow();
        assert_eq!(frames.len(), 2);
        let a = &frames[0].path[0];
        let b = &frames[1].path[0];
        assert_eq!((a.element, b.element), (child, child));
        assert_eq!(a.id, "initial");
        assert_eq!(a.value.as_deref(), Some("old"));
        assert_eq!(a.r#type, Some("radio"));
        assert_eq!(a.checked, Some(true));
        assert_eq!(a.indeterminate, None);
        assert_eq!(b.id, "updated");
        assert_eq!(b.value.as_deref(), Some("new"));
        assert_eq!(b.r#type, Some("checkbox"));
        assert_eq!(b.checked, Some(false));
        assert_eq!(b.indeterminate, Some(true));
    }

    #[test]
    fn first_global_registration_does_not_change_an_in_flight_rust_path() {
        let router = Router::default();
        let child = router.mount(None).unwrap();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = seen.clone();
        router
            .listen(child, Kind::Click, Options::default(), move |r, c| {
                let frame = r.listener_frame(c);
                let ids = frame.path.iter().map(|t| t.element).collect::<Vec<_>>();
                let doc = r.environment_target(false);
                let win = r.environment_target(true);
                assert_eq!(ids, [child, doc, win]);
                let log = log.clone();
                r.listen(doc, Kind::Click, Options::default(), move |r, c| {
                    let frame = r.listener_frame(c);
                    assert_eq!(
                        frame.path.iter().map(|t| t.element).collect::<Vec<_>>(),
                        ids
                    );
                    log.borrow_mut().push(frame.current);
                })
                .unwrap();
            })
            .unwrap();
        router
            .dispatch_event(
                child,
                &KernelEvent::custom(
                    "click",
                    (),
                    super::super::EventInit {
                        bubbles: true,
                        ..Default::default()
                    },
                ),
            )
            .unwrap();
        assert_eq!(*seen.borrow(), [1]);
    }
    #[test]
    fn document_frames_keep_the_actual_current_target_and_load_boundary() {
        let router = Router::default();
        let root = router.mount(None).unwrap();
        let child = router.mount(Some(root)).unwrap();
        let doc = router.environment_target(false);
        let win = router.environment_target(true);
        let seen = Rc::new(RefCell::new(Vec::new()));
        for node in [root, doc, win] {
            for kind in [Kind::Click, Kind::Load] {
                let seen = seen.clone();
                router
                    .listen(
                        node,
                        kind,
                        Options {
                            capture: true,
                            ..Default::default()
                        },
                        move |r, c| {
                            r.listener_frame(c)
                                .run(|| {
                                    let e = Event::current()?;
                                    assert_eq!(e.current_target().unwrap().element, node);
                                    let path = e
                                        .composed_path()
                                        .iter()
                                        .map(|t| t.element)
                                        .collect::<Vec<_>>();
                                    let expected = [child, root, doc, win];
                                    assert_eq!(
                                        path,
                                        &expected[..if kind == Kind::Load { 3 } else { 4 }]
                                    );
                                    seen.borrow_mut().push(node);
                                    Ok(())
                                })
                                .unwrap();
                        },
                    )
                    .unwrap();
            }
        }
        for name in ["click", "load"] {
            router
                .dispatch_event(child, &KernelEvent::custom(name, (), Default::default()))
                .unwrap();
        }
        assert_eq!(*seen.borrow(), [win, doc, root, doc, root]);
    }
    #[test]
    fn select_patch_changes_the_later_target_read_without_redispatch() {
        for rendered in [false, true] {
            let router = Router::default();
            let parent = router.mount(None).unwrap();
            let child = router.mount(Some(parent)).unwrap();
            let seen = Rc::new(RefCell::new(Vec::new()));
            for (node, capture) in [(parent, true), (child, false), (parent, false)] {
                let seen = seen.clone();
                router
                    .listen(
                        node,
                        Kind::Change,
                        Options {
                            capture,
                            ..Default::default()
                        },
                        move |r, c| {
                            let frame = r.listener_frame(c);
                            assert_eq!(frame.render_slots.is_some(), node == child);
                            let mut decision = frame
                                .run(|| {
                                    let event = Event::current()?;
                                    seen.borrow_mut().push((
                                        event.identity(),
                                        event.snapshot().unwrap().phase,
                                        event.target().value.clone(),
                                    ));
                                    Ok(())
                                })
                                .unwrap();
                            decision.selection = (rendered && node == child).then(|| "a".into());
                            decision.apply(c);
                        },
                    )
                    .unwrap();
            }
            let mut event =
                KernelEvent::new(Kind::Change, Data::SelectValue("b".into()), true, false).unwrap();
            event.watch_select_render(vec![4], 3);
            router.dispatch(child, &event).unwrap();
            let seen = seen.borrow();
            let id = seen[0].0;
            assert_eq!(
                &*seen,
                &[
                    (id, Phase::Capture, Some("b".into())),
                    (id, Phase::Target, Some("b".into())),
                    (
                        id,
                        Phase::Bubble,
                        Some(if rendered { "a" } else { "b" }.into())
                    ),
                ]
            );
        }
    }
    #[test]
    fn snapshots_validate_phase_and_anonymous_path_positions() {
        let router = Router::default();
        let root = router.mount(None).unwrap();
        router.set_id(root, Some("root")).unwrap();
        let parent = router.mount(Some(root)).unwrap();
        let child = router.mount(Some(parent)).unwrap();
        let seen = Rc::new(Cell::new(false));
        let called = seen.clone();
        router
            .listen(parent, Kind::Click, Options::default(), move |r, c| {
                let mut retained = None;
                r.listener_frame(c)
                    .run(|| {
                        let event = Event::current()?;
                        let snapshot = event.snapshot().unwrap();
                        assert_eq!(snapshot.kind, Kind::Click);
                        assert_eq!(snapshot.phase, Phase::Bubble);
                        assert_eq!(snapshot.event_phase(), 3);
                        assert_eq!(snapshot.current_target_id(), "");
                        assert_eq!(snapshot.composed_path().ids(), &["", "", "root", "", ""]);
                        assert!(event.composed_path()[3].is_document());
                        assert!(event.composed_path()[4].is_window());
                        assert_eq!(snapshot.composed_path().current_index(), 1);
                        assert!(!snapshot.default_prevented);
                        event.prevent_default();
                        assert!(event.snapshot().unwrap().default_prevented);
                        assert!(!snapshot.default_prevented);
                        retained = Some(event);
                        Ok(())
                    })
                    .unwrap();
                // Outside dispatch the phase is NONE and there is no live snapshot.
                let expired = retained.unwrap();
                assert_eq!(expired.event_phase(), 0);
                assert!(expired.snapshot().is_none());
                for invalidate in [
                    (|f: &mut Frame| f.phase = Phase::Target) as fn(&mut Frame),
                    |f| f.time = f64::NAN,
                    |f| f.time = -1.,
                    |f| f.name = "bad".into(),
                    |f| f.current = f.path.len(),
                    |f| {
                        f.cancelable = false;
                        f.initial = true;
                    },
                ] {
                    let mut frame = r.listener_frame(c);
                    invalidate(&mut frame);
                    frame
                        .run(|| {
                            assert!(Event::current()?.snapshot().is_none());
                            Ok(())
                        })
                        .unwrap();
                }
                called.set(true);
            })
            .unwrap();
        let click =
            KernelEvent::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap();
        router.dispatch(child, &click).unwrap();
        assert!(seen.get());
    }
    #[test]
    fn nested_frames_restore_outer_dispatch() {
        let router = Router::default();
        let outer = router.mount(None).unwrap();
        let inner = router.mount(None).unwrap();
        let click = || {
            KernelEvent::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap()
        };
        router
            .listen(inner, Kind::Click, Options::default(), move |r, c| {
                let parent = Event::current().unwrap();
                let decision = r
                    .listener_frame(c)
                    .run(|| {
                        assert!(parent.forward().is_err());
                        let nested = Event::current()?;
                        assert_eq!(nested.target().element, inner);
                        nested.prevent_default();
                        Ok(())
                    })
                    .unwrap();
                decision.apply(c);
                parent.forward().unwrap();
            })
            .unwrap();
        router
            .listen(outer, Kind::Click, Options::default(), move |r, c| {
                r.listener_frame(c)
                    .run(|| {
                        let parent = Event::current()?;
                        let child = click();
                        r.dispatch(inner, &child).unwrap();
                        assert!(child.default_prevented());
                        assert!(!parent.default_prevented());
                        assert_eq!(Event::current()?.target().element, outer);
                        parent.forward()?;
                        Ok(())
                    })
                    .unwrap()
                    .apply(c);
            })
            .unwrap();
        let event = click();
        router.dispatch(outer, &event).unwrap();
        assert!(!event.default_prevented());
        assert!(Event::current().is_err());
    }

    #[test]
    fn nested_frame_unwinds_and_rejects_an_active_ancestor() {
        let router = Router::default();
        let el = router.mount(None).unwrap();
        router
            .listen(el, Kind::Click, Options::default(), |r, c| {
                r.listener_frame(c)
                    .run(|| {
                        let outer = Event::current()?;
                        let nested = || {
                            let mut frame = r.listener_frame(c);
                            frame.identity = super::super::unique();
                            frame
                        };
                        assert!(matches!(
                            nested().run(|| {
                                assert!(matches!(
                                    r.listener_frame(c).run(|| Ok(())),
                                    Err(crate::Error::Busy)
                                ));
                                Err(crate::Error::Closed)
                            }),
                            Err(crate::Error::Closed)
                        ));
                        outer.forward()?;
                        let mut retained = None;
                        assert!(
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                let _ = nested().run(|| {
                                    retained = Some(Event::current()?);
                                    panic!("listener");
                                });
                            }))
                            .is_err()
                        );
                        let expired = retained.unwrap();
                        assert_eq!(expired.event_phase(), 0);
                        assert!(expired.current_target().is_none());
                        outer.forward()?;
                        Ok(())
                    })
                    .unwrap();
            })
            .unwrap();
        let click =
            KernelEvent::new(Kind::Click, Data::Pointer(Pointer::default()), true, true).unwrap();
        router.dispatch(el, &click).unwrap();
        assert!(Event::current().is_err());
    }

    #[test]
    fn typed_controls_preserve_cancellation_and_reset_stops_on_reuse() {
        for cancelable in [false, true] {
            for passive in [false, true] {
                for immediate in [false, true] {
                    exercise_controls(cancelable, passive, immediate);
                }
            }
        }
    }

    fn exercise_controls(cancelable: bool, passive: bool, immediate: bool) {
        let router = Router::default();
        let parent = router.mount(None).unwrap();
        let child = router.mount(Some(parent)).unwrap();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let first = calls.clone();
        let canceled = cancelable && !passive;
        router
            .listen(
                child,
                Kind::Beforeinput,
                Options {
                    once: true,
                    passive,
                    ..Default::default()
                },
                move |r, c| {
                    first.borrow_mut().push("first");
                    let decision = r
                        .listener_frame(c)
                        .run(|| {
                            let e = InputEvent::current()?;
                            e.prevent_default();
                            e.stop_propagation();
                            if immediate {
                                e.stop_immediate_propagation();
                            }
                            e.prevent_default();
                            assert_eq!(e.default_prevented(), canceled);
                            Ok(())
                        })
                        .unwrap();
                    decision.apply(c);
                },
            )
            .unwrap();
        for (target, label) in [(child, "tail"), (parent, "parent")] {
            let seen = calls.clone();
            router
                .listen(
                    target,
                    Kind::Beforeinput,
                    Options::default(),
                    move |_, c| {
                        assert_eq!(c.event.default_prevented(), canceled);
                        seen.borrow_mut().push(label);
                    },
                )
                .unwrap();
        }
        let event = KernelEvent::new(
            Kind::Beforeinput,
            Data::Input {
                target_value: None,
                input_type: "insertText".into(),
                data: Some("x".into()),
                is_composing: false,
            },
            true,
            cancelable,
        )
        .unwrap();
        router.dispatch(child, &event).unwrap();
        let mut expected = vec!["first"];
        if !immediate {
            expected.push("tail");
        }
        assert_eq!(*calls.borrow(), expected);
        router.dispatch(child, &event).unwrap();
        expected.extend(["tail", "parent"]);
        assert_eq!(*calls.borrow(), expected);
        assert_eq!(event.default_prevented(), canceled);
    }

    #[test]
    fn controls_are_scoped_and_passive_is_enforced() {
        for passive in [false, true] {
            let router = Router::default();
            let el = router.mount(None).unwrap();
            router.set_id(el, Some("field")).unwrap();
            let retained = Rc::new(RefCell::new(None));
            let out = retained.clone();
            router
                .listen(
                    el,
                    Kind::Beforeinput,
                    Options {
                        passive,
                        ..Default::default()
                    },
                    move |router, c| {
                        let decision = router
                            .listener_frame(c)
                            .run(|| {
                                let e = InputEvent::current()?;
                                assert_eq!(e.target().element, el);
                                assert_eq!(e.current_target().unwrap().id, "field");
                                assert_eq!(e.data(), Some("X"));
                                assert_eq!(e.event_phase(), 2);
                                assert!(PointerEvent::current().is_err());
                                assert!(matches!(
                                    router.listener_frame(c).run(|| Ok(())),
                                    Err(crate::Error::Busy)
                                ));
                                e.prevent_default();
                                assert_eq!(e.default_prevented(), !passive);
                                e.stop_immediate_propagation();
                                e.forward()?;
                                out.replace(Some(e));
                                Ok(())
                            })
                            .unwrap();
                        decision.apply(c);
                    },
                )
                .unwrap();
            router
                .listen(el, Kind::Beforeinput, Options::default(), |_, _| {
                    panic!("stopped listener ran")
                })
                .unwrap();
            let event = KernelEvent::new(
                Kind::Beforeinput,
                Data::Input {
                    target_value: Some("A".into()),
                    input_type: "insertText".into(),
                    data: Some("X".into()),
                    is_composing: false,
                },
                true,
                true,
            )
            .unwrap();
            router.dispatch(el, &event).unwrap();
            let e = retained.take().unwrap();
            assert_eq!(e.event_phase(), 0);
            assert!(e.current_target().is_none() && e.composed_path().is_empty());
            assert!(e.forward().is_err() && Event::current().is_err());
            e.prevent_default();
            assert_eq!(event.default_prevented(), !passive);
        }
    }

    #[test]
    fn live_payload_updates_reach_the_router() {
        use crate::events::{ClipboardAction, ClipboardDecision, FormData};
        let router = Router::default();
        let el = router.mount(None).unwrap();
        router
            .listen(el, Kind::Copy, Options::default(), |r, c| {
                r.listener_frame(c)
                    .run(|| {
                        let e = ClipboardEvent::current()?;
                        assert!(e.set_text("custom"));
                        e.prevent_default();
                        Ok(())
                    })
                    .unwrap()
                    .apply(c);
            })
            .unwrap();
        assert_eq!(
            router.clipboard(el, ClipboardAction::Copy).unwrap(),
            ClipboardDecision::Write("custom".into())
        );
        router
            .listen(el, Kind::Formdata, Options::default(), |r, c| {
                r.listener_frame(c)
                    .run(|| {
                        FormDataEvent::current()?
                            .form_data()
                            .append("key", "second");
                        Ok(())
                    })
                    .unwrap()
                    .apply(c);
            })
            .unwrap();
        let form = FormData::default();
        form.append("key", "first");
        let e =
            KernelEvent::new(Kind::Formdata, Data::FormData(form.clone()), true, false).unwrap();
        router.dispatch(el, &e).unwrap();
        assert_eq!(form.get_all("key"), ["first", "second"]);
    }

    #[test]
    fn transfer_permissions_follow_dispatch_not_retained_handles() {
        use crate::events::{DragSession, Transfer};
        let router = Router::default();
        let el = router.mount(None).unwrap();
        let session = DragSession::new(Transfer {
            files: vec!["private/example".into()],
            ..Default::default()
        });
        let retained = Rc::new(RefCell::new(None::<DragEvent>));
        for kind in [Kind::Dragstart, Kind::Dragover, Kind::Drop, Kind::Dragend] {
            let saved = retained.clone();
            router
                .listen(el, kind, Options::default(), move |r, c| {
                    r.listener_frame(c)
                        .run(|| {
                            let e = DragEvent::current()?;
                            if let Some(old) = saved.take() {
                                assert!(old.types().is_empty());
                                assert!(old.get_data("text").is_empty());
                                assert!(!old.set_data("text", "expired"));
                                assert!(!old.set_drop_effect("none"));
                            }
                            if kind == Kind::Dragstart {
                                assert_eq!(e.types(), ["Files"]);
                                assert!(e.set_data("text", "value"));
                                assert!(e.set_effect_allowed("copyMove"));
                            } else {
                                assert_eq!(e.effect_allowed(), "copyMove");
                                assert!(!e.clear_data(None));
                                assert!(!e.set_effect_allowed("all"));
                                assert!(!e.set_data("text", "wrong"));
                                assert_eq!(
                                    e.get_data("text"),
                                    if kind == Kind::Drop { "value" } else { "" }
                                );
                            }
                            assert_eq!(e.types(), ["text/plain", "Files"]);
                            if kind == Kind::Dragover {
                                assert!(e.set_drop_effect("move"));
                            }
                            if matches!(kind, Kind::Dragover | Kind::Drop) {
                                e.prevent_default();
                            }
                            if matches!(kind, Kind::Drop | Kind::Dragend) {
                                assert_eq!(e.drop_effect(), "move");
                            }
                            saved.replace(Some(e));
                            Ok(())
                        })
                        .unwrap()
                        .apply(c);
                })
                .unwrap();
            session
                .dispatch(&router, el, kind, Pointer::default())
                .unwrap();
        }
        assert_eq!(session.payload().files[0].to_str(), Some("private/example"));
    }
}
