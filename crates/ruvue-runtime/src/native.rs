//! A native port belongs to one script worker. Only owned messages cross threads.
use serde_json::{Value, json};
use std::{
    any::Any,
    collections::BTreeMap,
    future::Future,
    marker::PhantomData,
    ops::Deref,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        mpsc::{self, Receiver, SyncSender},
    },
    task::{Context, Poll, Wake, Waker},
    thread,
    time::Duration,
};
type Object = dyn Any + Send + Sync;
type WakeFn = Box<dyn Fn() + Send>;
type Outcome<T> = Result<T, String>;
const TASKS: usize = 32;
const MESSAGES: usize = 256;
const OBJECTS: usize = 4096;
const PAYLOAD: usize = 1024 * 1024;

/// Shared native value. The script receives an opaque, disposable reference.
pub struct Handle<T>(Arc<T>);
impl<T> Handle<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(value))
    }
}
impl<T> Deref for Handle<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
enum Packet {
    Event(String),
    Completion(String),
}
struct State {
    window: OnceLock<Box<Object>>,
    objects: Mutex<BTreeMap<usize, Arc<Object>>>,
    serial: AtomicUsize,
    active: AtomicUsize,
    closed: AtomicBool,
    sleepers: Mutex<BTreeMap<usize, SyncSender<()>>>,
    wake: Mutex<Option<WakeFn>>,
    tx: SyncSender<Packet>,
    // Last field: the close receipt covers destructors of retained callbacks.
    _run: crate::teardown::Ticket,
}
#[derive(Clone)]
pub struct NativePort(Arc<State>);
pub struct NativeHub {
    port: NativePort,
    rx: Receiver<Packet>,
}
impl NativeHub {
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::sync_channel(MESSAGES);
        let port = NativePort(Arc::new(State {
            _run: Default::default(),
            window: OnceLock::new(),
            objects: Mutex::default(),
            serial: AtomicUsize::new(1),
            active: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
            sleepers: Mutex::default(),
            wake: Mutex::new(Some(Box::new(wake))),
            tx,
        }));
        Self { port, rx }
    }
    pub fn port(&self) -> NativePort {
        self.port.clone()
    }
    pub fn attach<W: Any + Send + Sync>(&self, window: W) {
        let _ = self.port.0.window.set(Box::new(window));
    }
    pub fn next_message(&self, wait: Option<Duration>) -> Outcome<Option<String>> {
        let message = match self.rx.try_recv() {
            Ok(message) => message,
            Err(_) if wait.is_some() && self.port.0.active.load(SeqCst) > 0 => self
                .rx
                .recv_timeout(wait.unwrap())
                .map_err(|_| "Native task timed out")?,
            _ => return Ok(None),
        };
        match message {
            Packet::Completion(data) => {
                self.port.0.active.fetch_sub(1, SeqCst);
                Ok(Some(data))
            }
            Packet::Event(data) => Ok(Some(data)),
        }
    }
}
impl Drop for NativeHub {
    fn drop(&mut self) {
        self.port.0.closed.store(true, SeqCst);
        for t in self.port.0.sleepers.lock().unwrap().values() {
            let _ = t.try_send(());
        }
        self.port.0.wake.lock().unwrap().take();
        let objects = std::mem::take(&mut *self.port.0.objects.lock().unwrap());
        drop(objects);
    }
}
pub struct NativeContext<W> {
    port: NativePort,
    marker: PhantomData<W>,
}
impl<W> Clone for NativeContext<W> {
    fn clone(&self) -> Self {
        self.port.context()
    }
}
impl<W: Any> NativeContext<W> {
    /// The live desktop proxy, available after first presentation.
    pub fn window(&self) -> Outcome<&W> {
        self.port.check()?;
        self.port
            .0
            .window
            .get()
            .and_then(|w| w.downcast_ref())
            .ok_or_else(|| {
                "Window unavailable before first presentation or in an offline host".into()
            })
    }
    pub fn is_closed(&self) -> bool {
        self.port.is_closed()
    }
    /// Queue an owned event for listeners in this session.
    pub fn emit(&self, event: &str, value: impl serde::Serialize) -> Outcome<()> {
        if event.is_empty() {
            return Err("Empty native event name".into());
        }
        let message = serde_json::to_string(&(event, value)).map_err(|e| e.to_string())?;
        self.port.check()?;
        if message.len() > PAYLOAD {
            return Err("Event exceeds 1 MiB".into());
        }
        self.port
            .0
            .tx
            .try_send(Packet::Event(message))
            .map_err(|_| "Native event queue full or closed")?;
        self.port.notify();
        Ok(())
    }
}
impl NativePort {
    pub fn context<W>(&self) -> NativeContext<W> {
        NativeContext {
            port: self.clone(),
            marker: PhantomData,
        }
    }
    pub fn is_closed(&self) -> bool {
        self.0.closed.load(SeqCst)
    }
    fn check(&self) -> Outcome<()> {
        if self.is_closed() {
            Err("Native session closed".into())
        } else {
            Ok(())
        }
    }
    pub fn notify(&self) {
        if let Some(f) = self.0.wake.lock().unwrap().as_ref() {
            f()
        }
    }
    pub fn store<T: Any + Send + Sync>(&self, value: Handle<T>) -> Outcome<usize> {
        let mut map = self.0.objects.lock().unwrap();
        self.check()?;
        if map.len() >= OBJECTS {
            return Err("Native handle limit reached".into());
        }
        let id = self.0.serial.fetch_add(1, SeqCst);
        map.insert(id, value.0);
        Ok(id)
    }
    pub fn get<T: Any + Send + Sync>(&self, id: usize) -> Outcome<Handle<T>> {
        self.check()?;
        let object = self
            .0
            .objects
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or("Released native handle")?;
        object
            .downcast::<T>()
            .map(Handle)
            .map_err(|_| "Wrong native handle type".into())
    }
    pub fn release(&self, id: usize) -> bool {
        let removed = self.0.objects.lock().unwrap().remove(&id);
        removed.is_some()
    }
    pub fn spawn(&self, task: impl FnOnce() -> Outcome<Value> + Send + 'static) -> Outcome<usize> {
        self.check()?;
        let state = &self.0;
        state
            .active
            .try_update(SeqCst, SeqCst, |n| (n < TASKS).then_some(n + 1))
            .map_err(|_| "Native task limit reached")?;
        let id = state.serial.fetch_add(1, SeqCst);
        let port = self.clone();
        let result = thread::Builder::new()
            .name("ruvue-native".into())
            .spawn(move || {
                let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task))
                    .unwrap_or_else(|_| Err("Native task panicked".into()));
                let mut message = match value {
                    Ok(v) => json!([id, true, v]),
                    Err(e) => json!([id, false, e]),
                }
                .to_string();
                if message.len() > PAYLOAD {
                    message = json!([id, false, "Task result exceeds 1 MiB"]).to_string()
                }
                if !port.is_closed() {
                    let _ = port.0.tx.send(Packet::Completion(message));
                }

                port.notify();
            });
        if let Err(e) = result {
            state.active.fetch_sub(1, SeqCst);
            return Err(e.to_string());
        }
        Ok(id)
    }
}
struct Signal(SyncSender<()>);
impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        let _ = self.0.try_send(());
    }
}
/// Poll a standalone future on its native task thread. No engine/renderer access.
pub fn block_on<F: Future>(port: &NativePort, future: F) -> Outcome<F::Output> {
    struct Registration<'a>(&'a State, usize);
    impl Drop for Registration<'_> {
        fn drop(&mut self) {
            self.0.sleepers.lock().unwrap().remove(&self.1);
        }
    }
    let state = &*port.0;
    let id = state.serial.fetch_add(1, SeqCst);
    let (wake, ready) = mpsc::sync_channel(1);
    state.sleepers.lock().unwrap().insert(id, wake.clone());
    let _registration = Registration(state, id);
    let waker = Waker::from(Arc::new(Signal(wake)));
    let mut ctx = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        port.check()?;
        if let Poll::Ready(v) = future.as_mut().poll(&mut ctx) {
            return Ok(v);
        }
        ready.recv().map_err(|_| "Native session closed")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_is_attached_once_per_session() {
        let h = NativeHub::new(|| {});
        let ctx = h.port().context::<String>();
        assert!(ctx.window().is_err());
        h.attach("First".to_string());
        h.attach("Second".to_string());
        assert_eq!(ctx.window().unwrap(), "First");
        assert!(
            NativeHub::new(|| {})
                .port()
                .context::<String>()
                .window()
                .is_err()
        );
        drop(h);
        assert!(ctx.window().is_err());
        assert!(ctx.emit("after", true).is_err());
    }
    #[test]
    fn events_are_bounded_and_ordered() {
        let h = NativeHub::new(|| {});
        let ctx = h.port().context::<()>();
        for i in 0..MESSAGES {
            ctx.emit("tick", i).unwrap()
        }
        assert!(ctx.emit("overflow", 0).is_err());
        for i in 0..MESSAGES {
            assert_eq!(
                h.next_message(None).unwrap().unwrap(),
                json!(["tick", i]).to_string()
            )
        }
        assert!(ctx.emit("", "").is_err());
        assert!(ctx.emit("too-large", "x".repeat(PAYLOAD)).is_err());
    }
    #[test]
    fn disposal_retains_in_flight_references() {
        let h = NativeHub::new(|| {});
        let p = h.port();
        let data = Arc::new(123);
        let id = p.store(Handle::new(data.clone())).unwrap();
        assert!(p.get::<String>(id).is_err());
        let live = p.get::<Arc<i32>>(id).unwrap();
        assert!(p.release(id));
        assert!(!p.release(id));
        assert!(p.get::<Arc<i32>>(id).is_err());
        assert_eq!(**live, 123);
        drop(live);
        p.store(Handle::new(data.clone())).unwrap();
        drop(h);
        assert_eq!(Arc::strong_count(&data), 1);
    }
    #[test]
    fn wake_during_poll_is_independent_of_thread_parking() {
        let hub = NativeHub::new(|| {});
        let port = hub.port();
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let mut first = true;
            let value = block_on(
                &port,
                std::future::poll_fn(|cx| {
                    if std::mem::take(&mut first) {
                        cx.waker().wake_by_ref();
                        // A nested library operation uses the thread park token.
                        thread::current().unpark();
                        thread::park();
                        Poll::Pending
                    } else {
                        Poll::Ready(42)
                    }
                }),
            );
            let _ = tx.send(value);
        });
        let result = rx.recv_timeout(Duration::from_secs(2));
        drop(hub);
        worker.join().unwrap();
        assert_eq!(result.unwrap().unwrap(), 42);
    }
    #[test]
    fn closed_worker_cancels_pending_future() {
        let h = NativeHub::new(|| {});
        let port = h.port();
        let (tx, rx) = mpsc::channel();
        let thread = thread::spawn(move || {
            block_on(&port, async move {
                tx.send(()).unwrap();
                std::future::pending::<()>().await
            })
        });
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        drop(h);
        assert!(thread.join().unwrap().is_err());
    }
    #[test]
    fn completions_are_correlated_and_limited() {
        let h = NativeHub::new(|| {});
        let p = h.port();
        let mut ids = BTreeMap::new();
        for i in 0..TASKS {
            let key = p.spawn(move || Ok(json!(i))).unwrap();
            ids.insert(key, i);
        }
        assert!(p.spawn(|| Ok(json!(0))).is_err());
        for _ in 0..TASKS {
            let data = h
                .next_message(Some(Duration::from_secs(3)))
                .unwrap()
                .unwrap();
            let (id, ok, n): (usize, bool, usize) = serde_json::from_str(&data).unwrap();
            assert!(ok);
            assert_eq!(ids.remove(&id), Some(n));
        }
        assert!(h.next_message(Some(Duration::ZERO)).unwrap().is_none());
    }
}
