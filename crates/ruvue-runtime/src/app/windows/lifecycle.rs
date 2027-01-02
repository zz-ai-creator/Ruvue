//! Typed synchronous lifecycle notifications. Never invoke or retire user code
//! while holding the window directory lock.
use super::*;
use crate::app::browser::{LifecycleEvent, ListenerId};
use std::sync::atomic::{AtomicU64, Ordering};
type Callback = Arc<dyn Fn(&mut LifecycleEvent) + Send + Sync>;
static NEXT: AtomicU64 = AtomicU64::new(1);
pub(super) struct Listeners<K>(Vec<(ListenerId, K, bool, Callback)>);
impl<K> Default for Listeners<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
pub(super) struct Batch(Vec<Callback>);
impl Batch {
    pub(super) fn emit(self, cancelable: bool) -> bool {
        let mut ev = LifecycleEvent {
            cancelable,
            prevented: false,
        };
        for handler in self.0 {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&mut ev))).is_err()
            {
                ev.prevent_default();
            }
        }
        ev.prevented
    }
}
impl<K: Copy + Eq> Listeners<K> {
    fn add(&mut self, kind: K, once: bool, handler: &Callback) -> Outcome<ListenerId> {
        if self.0.len() >= LIMIT {
            return Err(WindowError::Capacity);
        }
        let id = ListenerId(
            NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
                .map_err(|_| WindowError::Capacity)?,
        );
        self.0.push((id, kind, once, handler.clone()));
        Ok(id)
    }
    fn remove(&mut self, kind: K, id: ListenerId) -> Option<Callback> {
        let i = self.0.iter().position(|v| v.0 == id && v.1 == kind)?;
        Some(self.0.remove(i).3)
    }
    // Snapshot registration order. Removal inside a callback affects the next emit.
    pub(super) fn take(&mut self, kind: K) -> Batch {
        let mut handlers = Vec::new();
        self.0.retain(|(_, k, once, f)| {
            if *k != kind {
                return true;
            }
            handlers.push(f.clone());
            !once
        });
        Batch(handlers)
    }
}
impl App {
    pub fn once(
        &self,
        event: AppLifecycle,
        listener: impl Fn(&mut LifecycleEvent) + Send + Sync + 'static,
    ) -> Outcome<ListenerId> {
        self.listen(event, true, Arc::new(listener))
    }

    pub fn on(
        &self,
        event: AppLifecycle,
        listener: impl Fn(&mut LifecycleEvent) + Send + Sync + 'static,
    ) -> Outcome<ListenerId> {
        self.listen(event, false, Arc::new(listener))
    }

    fn listen(&self, event: AppLifecycle, once: bool, handler: Callback) -> Outcome<ListenerId> {
        let book = self.book.upgrade().ok_or(WindowError::Destroyed)?;
        let mut b = book.lock().unwrap();
        if b.entries.is_empty() {
            return Err(WindowError::Destroyed);
        }
        b.listeners.add(event, once, &handler)
    }
    pub fn off(&self, event: AppLifecycle, id: ListenerId) -> Outcome<bool> {
        let book = self.book.upgrade().ok_or(WindowError::Destroyed)?;
        let removed = book.lock().unwrap().listeners.remove(event, id);
        Ok(removed.is_some())
    }
}
impl BrowserWindow {
    pub fn once(
        &self,
        event: WindowLifecycle,
        listener: impl Fn(&mut LifecycleEvent) + Send + Sync + 'static,
    ) -> Outcome<ListenerId> {
        self.listen(event, true, Arc::new(listener))
    }

    pub fn on(
        &self,
        event: WindowLifecycle,
        listener: impl Fn(&mut LifecycleEvent) + Send + Sync + 'static,
    ) -> Outcome<ListenerId> {
        self.listen(event, false, Arc::new(listener))
    }

    fn listen(&self, event: WindowLifecycle, once: bool, handler: Callback) -> Outcome<ListenerId> {
        self.entry(|e| {
            if event == WindowLifecycle::Close && !e.info.desktop_events {
                return Err(WindowError::Unsupported);
            }
            e.listeners.add(event, once, &handler)
        })
    }
    pub fn off(&self, event: WindowLifecycle, id: ListenerId) -> Outcome<bool> {
        let removed = self.entry(|e| Ok(e.listeners.remove(event, id)))?;
        Ok(removed.is_some())
    }
}
impl Host {
    /// Synchronous veto before the optional asynchronous close guard.
    #[doc(hidden)]
    pub fn prevent_window_close(&self, serial: u64) -> bool {
        let Ok(w) = self.browser_window() else {
            return false;
        };
        let Some(book) = w.book.upgrade() else {
            return false;
        };
        let (batch, epoch) = {
            let mut b = book.lock().unwrap();
            let Some(e) = b.entries.get_mut(&w.id) else {
                return false;
            };
            if e.dispatching_close || e.duplicate_close(serial) {
                return true;
            }
            e.dispatching_close = true;
            (e.listeners.take(WindowLifecycle::Close), b.quit_epoch)
        };
        let veto = batch.emit(true);
        let mut b = book.lock().unwrap();
        if let Some(e) = b.entries.get_mut(&w.id) {
            e.dispatching_close = false;
        }
        if veto && b.quit_epoch == epoch && b.quitting.take().is_some() {
            b.lifecycle.lock().unwrap().notify(AppEvent::QuitCancelled);
        }
        veto
    }
}
