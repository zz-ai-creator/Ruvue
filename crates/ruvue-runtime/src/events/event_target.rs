//! Synchronous EventTarget operations on a mounted router element.
use super::*;

/// Target-first path indices, shared with worker-side synthetic dispatch.
pub(crate) fn propagation(len: usize, bubbles: bool) -> impl Iterator<Item = (usize, bool, Phase)> {
    (0..len)
        .rev()
        .map(|i| {
            (
                i,
                true,
                if i == 0 {
                    Phase::Target
                } else {
                    Phase::Capture
                },
            )
        })
        .chain(
            (0..if bubbles { len } else { len.min(1) })
                .map(|i| (i, false, if i == 0 { Phase::Target } else { Phase::Bubble })),
        )
}

/// Clones refer to the same callback, like repeated references to a JS function.
#[derive(Clone)]
pub struct EventListener(Callback);
impl EventListener {
    pub fn new(callback: impl Fn(&Router, &Context<'_>) + 'static) -> Self {
        Self(Rc::new(callback))
    }
}
impl Router {
    fn listener_token(
        &self,
        at: Element,
        kind: Kind,
        listener: &EventListener,
        capture: bool,
    ) -> Option<Token> {
        self.nodes
            .borrow()
            .get(&at)?
            .listeners
            .iter()
            .find(|l| {
                l.kind == kind
                    && l.options.capture == capture
                    && Rc::ptr_eq(&l.callback, &listener.0)
            })
            .map(|l| l.id)
    }
    /// Existing registrations keep their original once/passive flags.
    pub fn add_event_listener(
        &self,
        at: Element,
        kind: Kind,
        listener: &EventListener,
        options: Options,
    ) -> Result<Token, Error> {
        if let Some(token) = self.listener_token(at, kind, listener, options.capture) {
            return Ok(token);
        }
        self.insert_listener(at, kind, options, listener.0.clone())
    }
    pub fn remove_event_listener(
        &self,
        at: Element,
        kind: Kind,
        listener: &EventListener,
        capture: bool,
    ) -> bool {
        self.listener_token(at, kind, listener, capture)
            .is_some_and(|token| self.remove(at, token))
    }
    /// False means the cancelable event was prevented.
    pub fn dispatch_event(&self, at: Element, event: &Event) -> Result<bool, Error> {
        Ok(!self.dispatch(at, event)?.default_prevented)
    }
}
