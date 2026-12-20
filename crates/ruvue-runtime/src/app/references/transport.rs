//! Synchronous worker-to-UI calls. Neither thread holds a host lock while
//! waiting for the other. Only the UI side touches Live, Router and Scene.
use super::*;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
#[doc(hidden)]
pub enum WebOp {
    Subscribe(String, bool, bool, u64),
    Unsubscribe(u64),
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
    Closed,
}
pub(crate) struct Call {
    target: u64,
    op: WebOp,
    reply: SyncSender<WebValue>,
    deadline: Instant,
}
impl Host {
    pub(crate) fn invoke(&self, target: u64, op: WebOp) -> WebValue {
        let (tx, rx) = sync_channel(1);
        let deadline = Instant::now() + Duration::from_secs(1);
        let wake = {
            let mut state = self.0.lock().unwrap();
            if state.view.is_none() {
                return WebValue::Missing;
            }
            if state.calls.len() >= 256 {
                return WebValue::Closed;
            }
            state.calls.push_back(Call {
                target,
                op,
                reply: tx,
                deadline,
            });
            state.wake.clone()
        };
        if let Some(notify) = wake {
            notify()
        }
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or(WebValue::Closed)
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
            if Instant::now() < call.deadline {
                let result = dispatch(call.target, call.op);
                let _ = call.reply.send(result);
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
            WebValue::Closed => {
                return Err(crate::Error::Script(
                    "UI request expired or disconnected".into(),
                ));
            }
            v => serde_json::json!(v),
        })
    }
}
