//! UI thread contract. A backend owns all toolkit handles and dirty tracking.
use crate::{Result, Value, Worker};

pub trait UiHost {
    type View;
    fn snapshot(&self, view: &Self::View) -> Result<Vec<Value>>;
    fn changes(
        &self,
        view: &Self::View,
        send: &mut dyn FnMut(usize, Value) -> Result<()>,
    ) -> Result<()>;
    /// Update the view and reset its dirty baseline before the next observation.
    fn apply(&self, view: &Self::View, slot: usize, value: Value) -> Result<()>;
}

pub struct HostSession<H: UiHost> {
    pub worker: Worker,
    pub host: H,
}
impl<H: UiHost> HostSession<H> {
    pub fn observe(&mut self, view: &H::View) -> Result<()> {
        self.host.changes(view, &mut |i, v| self.worker.edit(i, v))
    }
    pub fn publish(&mut self, view: &H::View, patch: Vec<(usize, u64, Value)>) -> Result<()> {
        for (slot, _, value) in patch {
            self.host.apply(view, slot, value)?
        }
        Ok(())
    }
}
