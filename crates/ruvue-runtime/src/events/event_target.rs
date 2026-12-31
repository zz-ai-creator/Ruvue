//! Synchronous EventTarget operations on a mounted router element.
use super::*;

/// Clones refer to the same callback, like repeated references to a JS function.
#[derive(Clone)]
pub struct EventListener(Callback);
impl EventListener {
    pub fn new(callback: impl Fn(&Router, &Context<'_>) + 'static) -> Self {
        Self(Rc::new(callback))
    }
}
/// Capture and callback identity are keyed by the exact DOM type string.
#[derive(Clone, Copy)]
pub struct EventName<'a>(pub(crate) Kind, pub(crate) Option<&'a str>);
impl From<Kind> for EventName<'_> {
    fn from(kind: Kind) -> Self {
        Self(kind, None)
    }
}
impl<'a> From<&'a str> for EventName<'a> {
    fn from(name: &'a str) -> Self {
        Kind::parse(name).map_or(Self(Kind::Custom, Some(name)), Self::from)
    }
}
impl Router {
    fn listener_token(
        &self,
        at: Element,
        name: EventName<'_>,
        listener: &EventListener,
        capture: bool,
    ) -> Option<Token> {
        self.nodes
            .borrow()
            .get(&at)?
            .listeners
            .iter()
            .find(|l| {
                l.kind == name.0
                    && l.custom_name.as_deref() == name.1
                    && l.options.capture == capture
                    && Rc::ptr_eq(&l.callback, &listener.0)
            })
            .map(|l| l.id)
    }
    /// Existing registrations keep their original once/passive flags.
    pub fn add_event_listener<'a>(
        &self,
        at: Element,
        name: impl Into<EventName<'a>>,
        listener: &EventListener,
        options: Options,
    ) -> Result<Token, Error> {
        let name = name.into();
        if let Some(token) = self.listener_token(at, name, listener, options.capture) {
            return Ok(token);
        }
        self.insert_listener(
            at,
            (name.0, name.1.map(Into::into)),
            options,
            listener.0.clone(),
            None,
            None,
        )
    }
    pub fn remove_event_listener<'a>(
        &self,
        at: Element,
        name: impl Into<EventName<'a>>,
        listener: &EventListener,
        capture: bool,
    ) -> bool {
        self.listener_token(at, name.into(), listener, capture)
            .is_some_and(|token| self.remove(at, token))
    }
    /// False means the cancelable event was prevented.
    pub fn dispatch_event(&self, at: Element, event: &Event) -> Result<bool, Error> {
        // DOM activation depends on the event interface as well as its name.
        // dispatchEvent bypasses user-input disabled boundaries, unlike click().
        let outcome =
            if super::activates_on_dispatch(event.event_type(), event.data().interface_name()) {
                self.click_with_boundary(at, event, DisabledBoundary::Dispatch)?
            } else {
                self.dispatch(at, event)?
            };
        Ok(!outcome.default_prevented)
    }
}

type WeakNodes = std::rc::Weak<RefCell<HashMap<Element, Node>>>;

#[derive(Default)]
pub(super) struct AbortState {
    reason: std::cell::OnceCell<DomException>,
    listeners: RefCell<HashMap<u64, (WeakNodes, Element)>>,
}

/// A UI-thread cancellation signal. A listener must never retain its owning tree.
#[derive(Clone)]
pub struct AbortSignal(pub(super) Rc<AbortState>);
impl AbortSignal {
    pub fn aborted(&self) -> bool {
        self.reason().is_some()
    }
    pub fn reason(&self) -> Option<&DomException> {
        self.0.reason.get()
    }
    pub fn throw_if_aborted(&self) -> Result<(), &DomException> {
        self.reason().map_or(Ok(()), Err)
    }
}

#[derive(Default)]
pub struct AbortController(Rc<AbortState>);
impl AbortController {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn signal(&self) -> AbortSignal {
        AbortSignal(self.0.clone())
    }
    /// Remove all registrations tied to this signal before releasing callbacks.
    /// A captured value can dispatch again from its destructor. That dispatch
    /// cannot reach another listener removed by this abort.
    pub fn abort(&self) {
        if self.0.reason.get().is_none() {
            self.abort_with_reason(DomException::new("Aborted", "AbortError"));
        }
    }
    /// The first reason is visible even during listener teardown.
    pub fn abort_with_reason(&self, reason: DomException) {
        if self.0.reason.set(reason).is_err() {
            return;
        }
        let pending = self.0.listeners.take();
        // Captured values can dispatch from Drop. Unlink the whole signal first.
        let retired: Vec<_> = pending
            .into_iter()
            .filter_map(|(id, (tree, at))| {
                Router::take_listener(tree.upgrade()?.as_ref(), at, Token(id))
            })
            .collect();
        drop(retired);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(s) = self.signal.as_ref().and_then(std::rc::Weak::upgrade) {
            s.listeners.borrow_mut().remove(&self.id.0);
        }
    }
}

impl Router {
    /// An already aborted signal installs nothing. A duplicate keeps its first signal.
    pub fn add_event_listener_with_signal<'a>(
        &self,
        at: Element,
        name: impl Into<EventName<'a>>,
        listener: &EventListener,
        options: Options,
        signal: &AbortSignal,
    ) -> Result<Option<Token>, Error> {
        if signal.aborted() {
            return Ok(None);
        }
        let name = name.into();
        if let Some(id) = self.listener_token(at, name, listener, options.capture) {
            return Ok(Some(id));
        }
        let id = self.insert_listener(
            at,
            (name.0, name.1.map(Into::into)),
            options,
            listener.0.clone(),
            Some(signal),
            None,
        )?;
        signal
            .0
            .listeners
            .borrow_mut()
            .insert(id.0, (Rc::downgrade(&self.nodes), at));
        Ok(Some(id))
    }
}
