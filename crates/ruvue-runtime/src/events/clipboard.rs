//! Plain-text clipboard access scoped to a single synchronous host dispatch.
use super::{Context, Data, Element, Error, Event, Kind, RefCell, Router, Transfer};

/// Only a successful platform read can supply a paste payload.
pub enum ClipboardAction<'a> {
    Copy,
    Cut,
    Paste(&'a str),
}

/// A custom write replaces the default action, including deletion on cut.
#[derive(Debug, PartialEq, Eq)]
pub enum ClipboardDecision {
    Default,
    Cancel,
    Write(String),
}

impl Context<'_> {
    /// Read the current paste payload without consulting the system clipboard.
    pub fn paste_text(&self) -> Option<&str> {
        let Data::Clipboard(data) = self.event.data() else {
            return None;
        };
        if self.event.kind() != Kind::Paste {
            return None;
        }
        data.strings
            .iter()
            .find(|(ty, _)| ty == "text/plain")
            .map(|(_, text)| text.as_str())
    }
    /// Stage text for copy or cut. Call prevent_default to commit the replacement.
    /// Synthetic dispatch, paste and unrelated events have no write channel.
    pub fn set_clipboard_text(&self, text: impl Into<String>) -> bool {
        if !matches!(self.event.kind(), Kind::Copy | Kind::Cut) {
            return false;
        }
        let Some(output) = self.transfer_output else {
            return false;
        };
        let text = text.into();
        output.replace(Some(text));
        true
    }
}
impl Router {
    /// The caller owns platform access and must check permissions and editor policy first.
    pub fn clipboard(
        &self,
        target: Element,
        action: ClipboardAction<'_>,
    ) -> Result<ClipboardDecision, Error> {
        let output = RefCell::new(None);
        let mut transfer = Transfer::default();
        let (kind, writer) = match action {
            ClipboardAction::Copy => (Kind::Copy, Some(&output)),
            ClipboardAction::Cut => (Kind::Cut, Some(&output)),
            ClipboardAction::Paste(text) => {
                transfer.strings.push(("text/plain".into(), text.into()));
                (Kind::Paste, None)
            }
        };
        let event = Event::new(kind, Data::Clipboard(transfer), true, true)?;
        let result = self.dispatch_scoped(target, &event, writer, None)?;
        Ok(if !result.target_alive {
            ClipboardDecision::Cancel
        } else if !result.default_prevented {
            ClipboardDecision::Default
        } else {
            output
                .into_inner()
                .map_or(ClipboardDecision::Cancel, ClipboardDecision::Write)
        })
    }
}
