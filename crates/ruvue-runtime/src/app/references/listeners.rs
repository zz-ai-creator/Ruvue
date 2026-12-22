use super::*;
use crate::events::{Kind, Options, Phase};

use crate::events::{Data, Event, Key, Pointer};
#[derive(Serialize, Debug)]
#[serde(untagged)]
pub enum NoticeData {
    Pointer(Pointer),
    Keyboard(Key),
    Wheel {
        #[serde(flatten)]
        mouse: Pointer,
        #[serde(rename = "deltaX")]
        x: f64,
        #[serde(rename = "deltaY")]
        y: f64,
        #[serde(rename = "deltaZ")]
        z: f64,
        #[serde(rename = "deltaMode")]
        mode: u8,
    },
    Empty {},
}
/// Read-only observation of an event already dispatched by the UI Router.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EventNotice {
    pub bubbles: bool,
    pub cancelable: bool,
    pub is_trusted: bool,
    pub time_stamp: f64,
    #[serde(flatten)]
    pub data: NoticeData,
    pub subscription: u64,
    pub event_phase: u8,
    pub target_id: Option<String>,
    pub current_target: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
}
type ActiveCallback = dyn Fn(&crate::events::Router, &crate::events::Context<'_>);
/// Owned by the logical mount. Router tokens can change across handle rebuilds.
#[doc(hidden)]
pub struct Registration {
    host: Host,
    id: u64,
    pub instance: u64,
    pub kind: Kind,
    options: Options,
    script: Option<std::rc::Rc<ActiveCallback>>,
    binding: Option<(crate::events::Element, crate::events::Token)>,
}
impl Registration {
    /// DOM registration order, kept as decimal text across the VM boundary.
    /// Custom names have no matching native template token.
    #[doc(hidden)]
    pub fn script_order(&self) -> String {
        self.binding
            .map_or(0, |(_, token)| token.sequence())
            .to_string()
    }
    pub fn active(&self) -> bool {
        self.host
            .0
            .lock()
            .unwrap()
            .active_subscriptions
            .contains(&self.id)
    }
    pub fn script_listener(
        &mut self,
        passive: bool,
        callback: impl Fn(&crate::events::Router, &crate::events::Context<'_>) + 'static,
    ) {
        self.options.passive = passive;
        self.script = Some(std::rc::Rc::new(callback));
    }
    pub fn bind(
        &mut self,
        router: &crate::events::Router,
        target: Option<crate::events::Element>,
    ) -> bool {
        let target = target.filter(|_| self.active());
        // Script-defined names have no platform producer. Keep the component
        // lifetime registration so removal still retires worker listeners.
        if self.kind == Kind::Custom {
            return target.is_some_and(|el| router.mounted(el));
        }
        if let Some((el, token)) = self.binding {
            if Some(el) == target && router.mounted(el) {
                return true;
            }
            router.remove(el, token);
            self.binding = None;
        }
        let Some(el) = target else { return false };
        let host = self.host.clone();
        let (id, instance, kind, once) = (self.id, self.instance, self.kind, self.options.once);
        let script = self.script.clone();
        let Ok(token) = router.listen(el, kind, self.options, move |router, ctx| {
            if let Some(callback) = &script {
                if !host.subscribed(id) {
                    return;
                }
                if once {
                    host.unsubscribe(id);
                }
                callback(router, ctx);
                return;
            }
            host.notify_event(
                id,
                instance,
                ctx.event,
                ctx.phase,
                router.id(ctx.target()),
                once,
            );
        }) else {
            return false;
        };
        self.binding = Some((el, token));
        true
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        let mut state = self.host.0.lock().unwrap();
        if state.active_subscriptions.remove(&self.id) {
            state.web_ready |= WebChanges::INPUT;
        }
    }
}
impl Host {
    #[doc(hidden)]
    pub fn registration(
        &self,
        id: u64,
        instance: u64,
        kind: Kind,
        capture: bool,
        once: bool,
    ) -> Registration {
        self.0.lock().unwrap().active_subscriptions.insert(id);
        Registration {
            host: self.clone(),
            id,
            instance,
            kind,
            options: Options {
                capture,
                once,
                passive: true,
            },
            script: None,
            binding: None,
        }
    }
    pub(crate) fn subscribed(&self, id: u64) -> bool {
        self.0.lock().unwrap().active_subscriptions.contains(&id)
    }
    pub(crate) fn unsubscribe(&self, id: u64) -> bool {
        let (removed, wake) = {
            let mut state = self.0.lock().unwrap();
            let before = state.notices.len();
            state.notices.retain(|n| n.subscription != id);
            let removed = state.active_subscriptions.remove(&id) || before != state.notices.len();
            (removed, state.wake.clone())
        };
        if removed && let Some(wake) = wake {
            wake()
        }
        removed
    }
    #[doc(hidden)]
    pub fn next_subscription(&self) -> u64 {
        let mut state = self.0.lock().unwrap();
        state.subscription += 1;
        state.subscription
    }
    #[doc(hidden)]
    pub fn notify_event(
        &self,
        subscription: u64,
        instance: u64,
        event: &Event,
        phase: Phase,
        target_id: Option<String>,
        once: bool,
    ) {
        let mut state = self.0.lock().unwrap();
        if !state.active_subscriptions.contains(&subscription) {
            return;
        }
        if once {
            state.active_subscriptions.remove(&subscription);
        }
        if state.notices.len() == 256 {
            state.notices.pop_front();
        }
        let origin = state.origin;
        state.web_ready |= WebChanges::INPUT;
        state.notices.push_back(EventNotice {
            subscription,
            bubbles: event.bubbles(),
            cancelable: event.cancelable(),
            is_trusted: event.is_trusted(),
            time_stamp: origin.elapsed_at(event.time_stamp()),
            data: match event.data() {
                Data::Pointer(p) | Data::Mouse(p) => NoticeData::Pointer(*p),
                Data::Keyboard(k) => NoticeData::Keyboard(k.clone()),
                Data::Wheel {
                    mouse,
                    delta: [x, y, z],
                    mode,
                } => NoticeData::Wheel {
                    mouse: *mouse,
                    x: *x,
                    y: *y,
                    z: *z,
                    mode: *mode as u8,
                },
                _ => NoticeData::Empty {},
            },
            kind: event.kind().spec().name,
            current_target: instance.to_string(),
            target_id,
            event_phase: match phase {
                Phase::Capture => 1,
                Phase::Target => 2,
                Phase::Bubble => 3,
            },
        });
    }
    pub(crate) fn retired_subscriptions(&self, ids: &[u64]) -> Vec<u64> {
        let state = self.0.lock().unwrap();
        ids.iter()
            .copied()
            .filter(|id| !state.active_subscriptions.contains(id))
            .collect()
    }
    pub(crate) fn take_events(&self, ids: &[u64]) -> (Vec<EventNotice>, Vec<u64>) {
        let mut state = self.0.lock().unwrap();
        let mut result = Vec::new();
        for _ in 0..state.notices.len() {
            let n = state.notices.pop_front().unwrap();
            if ids.contains(&n.subscription) {
                result.push(n)
            } else {
                state.notices.push_back(n)
            }
        }
        let retired = ids
            .iter()
            .copied()
            .filter(|id| !state.active_subscriptions.contains(id))
            .collect();
        (result, retired)
    }
}
pub struct Subscription {
    element: WebElement,
    id: u64,
}
impl Subscription {
    pub fn drain(&self) -> Vec<EventNotice> {
        self.element.host.take_events(&[self.id]).0
    }
    fn detach(&mut self) -> bool {
        if self.id == 0 {
            return false;
        }
        let id = std::mem::take(&mut self.id);
        self.element.host.unsubscribe(id)
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.detach();
    }
}
impl WebElement {
    pub fn add_event_listener(&self, kind: Kind, options: Options) -> Option<Subscription> {
        let id = self.host.next_subscription();
        self.test(WebOp::Subscribe(
            kind.spec().name.into(),
            options.capture,
            options.once,
            id,
        ))
        .then(|| Subscription {
            element: self.clone(),
            id,
        })
    }
    pub fn remove_event_listener(&self, sub: &mut Subscription) -> bool {
        self.instance == sub.element.instance
            && Arc::ptr_eq(&self.host.0, &sub.element.host.0)
            && sub.detach()
    }
}
