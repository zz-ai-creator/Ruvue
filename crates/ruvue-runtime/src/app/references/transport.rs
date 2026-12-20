//! Synchronous worker-to-UI calls. Neither thread holds a host lock while
//! waiting for the other. Only the UI side touches Live, Router and Scene.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
#[doc(hidden)]
pub enum WebOp {
    Subscribe(String, bool, bool, u64),
    Disconnected(Vec<String>),
    ById(String),
    First(String),
    All(String),
    Active,
    Parent,
    Closest(String),
    Matches(String),
    Connected,
    CanUse,
    Rect,
    Classes,
    Style,
    Layout,
    Focus,
    ScrollTo([f64; 2]),
    ScrollBy([f64; 2]),
    ScrollIntoView,
    ScrollTop,
    ScrollLeft,
    Selection,
    SetSelectionRange([usize; 2]),
    SelectedText,
    Select,
    ReadOnly,
    InsertText(String),
    Undo,
}
#[derive(Serialize, Debug)]
#[serde(untagged)]
#[doc(hidden)]
pub enum WebValue {
    Nodes(Vec<u64>),
    Bool(bool),
    Classes(Vec<String>),
    Rect(DomRect),
    Style(StyleSnapshot),
    Layout(LayoutObservation),
    Selection([usize; 2]),
    Text(String),
    Number(f64),
    InvalidSelector,
    Missing,
    Failure(WebError),
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WebError {
    QueueFull,
    Expired,
    Disconnected,
    UnsupportedEvent,
    ListenerLimit,
}
pub(crate) struct Call {
    target: u64,
    op: WebOp,
    reply: SyncSender<WebValue>,
    claimed: Arc<AtomicBool>,
    deadline: Instant,
}
impl Host {
    pub(crate) fn invoke(&self, target: u64, op: WebOp) -> WebValue {
        let result = self.invoke_until(target, op, Instant::now() + Duration::from_secs(1));
        if let WebValue::Failure(error) = result {
            self.0.lock().unwrap().web_error = Some(error);
        }
        result
    }
    /// Consume the latest transport or registration failure for this window.
    pub fn take_web_error(&self) -> Option<WebError> {
        self.0.lock().unwrap().web_error.take()
    }
    fn invoke_until(&self, target: u64, op: WebOp, deadline: Instant) -> WebValue {
        let claimed = Arc::new(AtomicBool::new(false));
        let (tx, rx) = sync_channel(1);
        let wake = {
            let mut state = self.0.lock().unwrap();
            if state.view.is_none() {
                return WebValue::Missing;
            }
            if state.calls.len() >= 256 {
                return WebValue::Failure(WebError::QueueFull);
            }
            state.calls.push_back(Call {
                target,
                op,
                reply: tx,
                claimed: claimed.clone(),
                deadline,
            });
            state.wake.clone()
        };
        if let Some(notify) = wake {
            notify()
        }
        // Exactly one side can claim the call. After UI acceptance a timeout
        // cannot be reported as cancellation of a mutation already in flight.
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(value) => value,
            Err(_) if !claimed.swap(true, Ordering::AcqRel) => WebValue::Failure(WebError::Expired),
            Err(_) => rx
                .recv()
                .unwrap_or(WebValue::Failure(WebError::Disconnected)),
        }
    }
    #[doc(hidden)]
    pub fn wake_ui(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.0.lock().unwrap().wake = Some(Arc::new(wake))
    }
    #[doc(hidden)]
    pub fn service_web(&self, mut dispatch: impl FnMut(u64, WebOp) -> WebValue) -> bool {
        let batch = std::mem::take(&mut self.0.lock().unwrap().calls);
        let serviced = !batch.is_empty();
        for call in batch {
            if Instant::now() < call.deadline && !call.claimed.swap(true, Ordering::AcqRel) {
                let result = dispatch(call.target, call.op);
                let _ = call.reply.send(result);
            } else {
                let _ = call.reply.send(WebValue::Failure(WebError::Expired));
            }
        }
        serviced
    }
    pub(crate) fn script_web(&self, token: &str, raw: &str) -> crate::Result<serde_json::Value> {
        let target = token
            .parse()
            .map_err(|_| crate::Error::Type("Invalid element token".into()))?;
        let op = serde_json::from_str(raw).map_err(|e| crate::Error::Type(e.to_string()))?;
        Ok(match self.invoke(target, op) {
            WebValue::Nodes(ids) => {
                serde_json::json!(ids.into_iter().map(|id| id.to_string()).collect::<Vec<_>>())
            }
            WebValue::InvalidSelector => {
                serde_json::json!({"error":"RUVUE-DOM-0012 UnsupportedSelector"})
            }
            WebValue::Failure(_) => serde_json::Value::Null,
            v => serde_json::json!(v),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expired_work_cannot_mutate_and_unsubscribe_bypasses_full_queue() {
        let h = Host::default();
        h.present(Viewport::default());
        let guard = h.registration(1, 9, crate::events::Kind::Click, false, false);
        for _ in 0..256 {
            assert!(matches!(
                h.invoke_until(9, WebOp::Undo, Instant::now()),
                WebValue::Failure(WebError::Expired)
            ));
        }
        assert!(!h.node(9).undo());
        assert_eq!(h.take_web_error(), Some(WebError::QueueFull));
        assert!(h.script_web("9", r#""undo""#).unwrap().is_null());
        assert_eq!(h.take_web_error(), Some(WebError::QueueFull));
        assert!(h.unsubscribe(1));
        assert!(!guard.active());
        h.service_web(|_, _| panic!("late mutation"));
    }
    #[test]
    fn accepted_operation_cannot_report_a_false_timeout() {
        let host = Host::default();
        host.present(Viewport::default());
        let (wake, ready) = std::sync::mpsc::channel();
        host.wake_ui(move || wake.send(()).unwrap());
        let deadline = Instant::now() + Duration::from_millis(150);
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| host.invoke_until(5, WebOp::Undo, deadline));
            ready.recv_timeout(Duration::from_secs(1)).unwrap();
            host.service_web(|_, _| {
                std::thread::sleep(
                    deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(10),
                );
                WebValue::Bool(true)
            });
            assert!(matches!(worker.join().unwrap(), WebValue::Bool(true)));
        });
    }
}
