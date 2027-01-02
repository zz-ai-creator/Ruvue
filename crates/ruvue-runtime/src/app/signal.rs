//! Shared state for native view getters. No window or worker is kept alive by a signal.
use crate::tasks::{Notifier, TaskPort};
use std::{
    cell::{OnceCell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

type Key = (String, String);
type Pending = BTreeMap<usize, Weak<Read>>;
#[derive(Default)]
struct Source {
    version: AtomicU64,
    readers: Mutex<Pending>,
}
type Dependencies = Vec<(Arc<Source>, u64)>;
scoped_tls::scoped_thread_local!(static TRACK:RefCell<Dependencies>);
scoped_tls::scoped_thread_local!(static BATCH:RefCell<BTreeMap<usize,Weak<Inbox>>>);

/// A clonable handle. Reads inside projected getters automatically subscribe that field.
pub struct Signal<T> {
    value: Arc<Mutex<Arc<T>>>,
    source: Arc<Source>,
}
impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            source: self.source.clone(),
        }
    }
}
impl<T: Default> Default for Signal<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}
impl<T> Signal<T> {
    pub fn new(value: T) -> Self {
        Self {
            value: Arc::new(Mutex::new(Arc::new(value))),
            source: Default::default(),
        }
    }
    /// Share the current immutable value without copying its contents.
    pub fn snapshot(&self) -> Arc<T> {
        let value = self.value.lock().unwrap();
        if TRACK.is_set() {
            TRACK.with(|set| {
                let mut deps = set.borrow_mut();
                if !deps.iter().any(|(s, _)| Arc::ptr_eq(s, &self.source)) {
                    deps.push((
                        self.source.clone(),
                        self.source.version.load(Ordering::Relaxed),
                    ));
                }
            })
        }
        value.clone()
    }
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.snapshot().as_ref().clone()
    }
    /// Publish only if unequal. Equality runs outside the lock and must be pure.
    /// A concurrent update can require another comparison.
    pub fn set(&self, value: T) -> bool
    where
        T: PartialEq,
    {
        loop {
            let old = self.value.lock().unwrap().clone();
            let same = *old == value;
            let mut current = self.value.lock().unwrap();
            // Holding old forces Arc::make_mut to detach on a concurrent update.
            if !Arc::ptr_eq(&current, &old) {
                continue;
            }
            if same {
                return false;
            }
            *current = Arc::new(value);
            self.source.version.fetch_add(1, Ordering::Relaxed);
            drop(current);
            self.source.publish();
            return true;
        }
    }
    /// Atomic read-modify-write. The closure and any Clone or Drop it invokes must not acquire locks or access signals.
    /// Returning normally always publishes. Outstanding snapshots use copy-on-write.
    pub fn update(&self, change: impl FnOnce(&mut T))
    where
        T: Clone,
    {
        {
            let mut current = self.value.lock().unwrap();
            change(Arc::make_mut(&mut current));
            self.source.version.fetch_add(1, Ordering::Relaxed);
        }
        self.source.publish()
    }
}
impl Source {
    fn publish(&self) {
        let readers = self
            .readers
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for read in readers {
            if let Some(read) = read.upgrade() {
                read.invalidate()
            }
        }
    }
}
/// Coalesce notifications from this thread until the outermost batch exits.
/// Values are visible immediately. A batch is not a transaction.
pub fn batch<R>(run: impl FnOnce() -> R) -> R {
    if BATCH.is_set() {
        return run();
    }
    #[derive(Default)]
    struct Flush(RefCell<BTreeMap<usize, Weak<Inbox>>>);
    impl Drop for Flush {
        fn drop(&mut self) {
            for queue in self.0.get_mut().values().filter_map(Weak::upgrade) {
                queue.wake.notify();
            }
        }
    }
    let guard = Flush::default();
    BATCH.set(&guard.0, run)
}
struct Inbox {
    wake: Notifier,
    dirty: Mutex<Pending>,
}
struct Read {
    key: Arc<Key>,
    field: usize,
    inbox: Weak<Inbox>,
    sources: Dependencies,
}
impl Read {
    fn id(&self) -> usize {
        std::ptr::from_ref(self) as usize
    }
    fn invalidate(self: &Arc<Self>) {
        let Some(queue) = self.inbox.upgrade() else {
            return;
        };
        queue
            .dirty
            .lock()
            .unwrap()
            .insert(self.id(), Arc::downgrade(self));
        if BATCH.is_set() {
            BATCH.with(|b| {
                b.borrow_mut()
                    .insert(Arc::as_ptr(&queue) as usize, Arc::downgrade(&queue));
            });
        } else {
            queue.wake.notify();
        }
    }
}
impl Drop for Read {
    fn drop(&mut self) {
        for (source, _) in &self.sources {
            source.readers.lock().unwrap().remove(&self.id());
        }
        if let Some(q) = self.inbox.upgrade() {
            q.dirty.lock().unwrap().remove(&self.id());
        }
    }
}

/// Exactly one lazy, bounded notification route per view, even for repeated rows.
pub(crate) struct Hub {
    port: TaskPort,
    inbox: OnceCell<Arc<Inbox>>,
}
impl Hub {
    pub(crate) fn new(port: TaskPort) -> Rc<Self> {
        Rc::new(Self {
            port,
            inbox: OnceCell::new(),
        })
    }
    pub(crate) fn active(&self) -> bool {
        self.inbox.get().is_some()
    }
    pub(crate) fn refresh(&self) {
        if let Some(queue) = self.inbox.get() {
            queue.wake.notify();
        }
    }
    pub(crate) fn drain(&self, id: usize) -> Option<Vec<(Arc<Key>, usize)>> {
        let queue = self.inbox.get()?;
        if queue.wake.id != id || !self.port.claim_notification(id) {
            return None;
        }
        let dirty = std::mem::take(&mut *queue.dirty.lock().unwrap());
        Some(
            dirty
                .into_values()
                .filter_map(|w| w.upgrade())
                .map(|r| (r.key.clone(), r.field))
                .collect(),
        )
    }
}
impl Drop for Hub {
    fn drop(&mut self) {
        if let Some(q) = self.inbox.get() {
            self.port.remove(q.wake.id)
        }
    }
}

pub(crate) struct Observer {
    hub: Rc<Hub>,
    key: Arc<Key>,
    reads: BTreeMap<usize, Arc<Read>>,
}
impl Observer {
    pub(crate) fn new(hub: Rc<Hub>, key: Key) -> Box<Self> {
        Box::new(Self {
            hub,
            key: Arc::new(key),
            reads: Default::default(),
        })
    }
    pub(crate) fn clear(&mut self) {
        self.reads.clear()
    }
    pub(crate) fn collect<T>(
        &mut self,
        field: usize,
        read: impl FnOnce() -> crate::Result<T>,
    ) -> crate::Result<T> {
        let deps = RefCell::new(Vec::new());
        let value = TRACK.set(&deps, read)?;
        let sources = deps.into_inner();
        if sources.is_empty() {
            self.reads.remove(&field);
            return Ok(value);
        }
        if self.hub.inbox.get().is_none() {
            let wake = self
                .hub
                .port
                .notification(&self.key)
                .map_err(|_| crate::Error::Busy)?;
            self.hub.inbox.get_or_init(|| {
                Arc::new(Inbox {
                    wake,
                    dirty: Default::default(),
                })
            });
        }
        let reader = Arc::new(Read {
            key: self.key.clone(),
            field,
            inbox: Arc::downgrade(self.hub.inbox.get().unwrap()),
            sources,
        });
        let mut changed = false;
        for (source, version) in &reader.sources {
            source
                .readers
                .lock()
                .unwrap()
                .insert(reader.id(), Arc::downgrade(&reader));
            // Close the interval between obtaining a snapshot and installing its listener.
            changed |= source.version.load(Ordering::Relaxed) != *version;
        }
        if changed {
            reader.invalidate()
        }
        self.reads.insert(field, reader);
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Barrier, atomic::AtomicBool};

    #[test]
    fn concurrent_equality_rechecks_value_before_reporting_no_change() {
        #[derive(Clone)]
        struct Value(i32, Arc<AtomicBool>, Arc<Barrier>);
        impl PartialEq for Value {
            fn eq(&self, other: &Self) -> bool {
                if self.1.swap(false, Ordering::SeqCst) {
                    self.2.wait();
                    self.2.wait();
                }
                self.0 == other.0
            }
        }
        let start = Arc::new(Barrier::new(2));
        let v = Value(1, Arc::new(AtomicBool::new(true)), start.clone());
        let signal = Signal::new(v.clone());
        let writer = signal.clone();
        let thread = std::thread::spawn(move || writer.set(v));
        start.wait();
        signal.update(|s| s.0 = 2);
        start.wait();
        assert!(thread.join().unwrap());
        assert_eq!(signal.snapshot().0, 1);
    }

    #[test]
    fn late_registration_rechecks_version_and_unmount_unsubscribes() {
        let port = TaskPort::default();
        let hub = Hub::new(port.clone());
        let mut observer = Observer::new(hub.clone(), ("root".into(), String::new()));
        let s = Signal::new(vec![1]);
        let old = observer
            .collect(3, || {
                let before = s.snapshot();
                assert!(Arc::ptr_eq(&before, &s.snapshot()));
                s.update(|v| v.push(2));
                Ok(before)
            })
            .unwrap();
        assert_eq!(*old, [1]);
        assert_eq!(*s.snapshot(), [1, 2]);
        let id = port.next(None).unwrap().unwrap();
        assert_eq!(hub.drain(id).unwrap()[0].1, 3);
        assert!(port.next(None).unwrap().is_none());
        assert_eq!(s.source.readers.lock().unwrap().len(), 1);
        drop(observer);
        assert!(s.source.readers.lock().unwrap().is_empty());
        s.set(vec![]);
        assert!(port.next(None).unwrap().is_none());
    }

    #[test]
    fn one_route_handles_more_than_the_task_limit_and_releases_pending_work() {
        let port = TaskPort::default();
        let hub = Hub::new(port.clone());
        let s = Signal::new(0);
        let mut readers = Vec::new();
        for i in 0..1100 {
            let mut observer = Observer::new(hub.clone(), ("row".into(), i.to_string()));
            observer.collect(0, || Ok(s.get())).unwrap();
            readers.push(observer);
        }
        s.set(1);
        let id = port.next(None).unwrap().unwrap();
        assert_eq!(hub.drain(id).unwrap().len(), 1100);
        assert!(port.next(None).unwrap().is_none());
        s.set(2);
        drop(readers);
        drop(hub);
        assert!(port.next(None).unwrap().is_none());
        assert!(s.source.readers.lock().unwrap().is_empty());
    }
}
