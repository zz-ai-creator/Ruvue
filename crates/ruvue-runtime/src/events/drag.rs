use super::*;

impl Context<'_> {
    /// Replace text/plain only during a host-authorized dragstart.
    pub fn set_drag_text(&self, text: impl Into<String>) -> bool {
        if self.event.kind() != Kind::Dragstart {
            return false;
        }
        let Some(out) = self.transfer_output else {
            return false;
        };
        out.replace(Some(text.into()));
        true
    }
    /// Synchronous listeners see earlier writes. Protected phases cannot read the payload.
    pub fn drag_text(&self) -> Option<String> {
        let Data::Drag { transfer, .. } = self.event.data() else {
            return None;
        };
        if !matches!(self.event.kind(), Kind::Dragstart | Kind::Drop) {
            return None;
        }
        self.transfer_output
            .and_then(|v| v.borrow().clone())
            .or_else(|| {
                transfer
                    .strings
                    .iter()
                    .find(|(k, _)| k == "text/plain")
                    .map(|(_, v)| v.clone())
            })
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum DragDecision {
    Cancel,
    Original,
    Text(String),
}
impl Router {
    /// Apply synchronous writes only after a successful, uncanceled dispatch.
    pub fn drag_start(
        &self,
        target: Element,
        mouse: Pointer,
        transfer: Transfer,
    ) -> Result<DragDecision, Error> {
        let event = Event::new(Kind::Dragstart, Data::Drag { mouse, transfer }, true, true)?;
        let out = RefCell::new(None);
        let result = self.dispatch_scoped(target, &event, Some(&out))?;
        Ok(if !result.target_alive || result.default_prevented {
            DragDecision::Cancel
        } else {
            out.into_inner()
                .map_or(DragDecision::Original, DragDecision::Text)
        })
    }
}
