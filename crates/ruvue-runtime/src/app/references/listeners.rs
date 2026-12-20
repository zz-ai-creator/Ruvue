use super::*;
use crate::events::{Kind, Options, Phase};

/// Read-only observation of an event already dispatched by the UI Router.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EventNotice {
    pub subscription: u64,
    pub event_phase: u8,
    pub target_id: Option<String>,
    pub current_target: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
}
#[doc(hidden)]
pub struct Registration(Host, u64);
impl Drop for Registration {
    fn drop(&mut self) {
        self.0
            .0
            .lock()
            .unwrap()
            .active_subscriptions
            .remove(&self.1);
    }
}
impl Host {
    #[doc(hidden)]
    pub fn registration(&self, id: u64) -> Registration {
        self.0.lock().unwrap().active_subscriptions.insert(id);
        Registration(self.clone(), id)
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
        kind: Kind,
        phase: Phase,
        target_id: Option<String>,
    ) {
        let mut state = self.0.lock().unwrap();
        if state.notices.len() == 256 {
            state.notices.pop_front();
        }
        state.notices.push_back(EventNotice {
            subscription,
            kind: kind.spec().name,
            current_target: instance.to_string(),
            target_id,
            event_phase: match phase {
                Phase::Capture => 1,
                Phase::Target => 2,
                Phase::Bubble => 3,
            },
        });
    }
    pub(crate) fn take_events(&self, ids: &[u64]) -> Vec<EventNotice> {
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
        result
    }
}
pub struct Subscription {
    element: WebElement,
    id: u64,
}
impl Subscription {
    pub fn drain(&self) -> Vec<EventNotice> {
        self.element.host.take_events(&[self.id])
    }
    fn detach(&mut self) -> bool {
        if self.id == 0 {
            return false;
        }
        let id = std::mem::take(&mut self.id);
        let removed = self.element.test(WebOp::Unsubscribe(id));
        self.element.host.take_events(&[id]);
        removed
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
