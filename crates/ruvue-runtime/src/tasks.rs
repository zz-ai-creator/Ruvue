//! Instance-local callbacks and one bounded completion queue per native window.
//! Only the job, its owned input and its result cross a thread boundary.
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
    time::Instant,
};

#[doc(hidden)]
pub mod listener;
#[cfg(test)]
mod tests;

const MAX_SLOTS: usize = 1024;
const MAX_RUNNING: usize = 16;
// Keep numeric task IDs exactly representable in the binding protocol.
const MAX_ID: u64 = (1 << 53) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskError {
    InvalidDelay,
    Busy,
    Unavailable,
    Panicked,
    Timeout,
}
type Outcome<T> = Result<T, TaskError>;

/// Cooperative cancellation. A cancelled job cannot update the component,
/// even if it never checks this token.
#[derive(Clone, Default)]
pub struct Cancellation(Arc<crate::resources::Cancellation>);
impl Cancellation {
    pub fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
    fn cancel(&self) {
        self.0.cancel();
    }
}

type Key = (String, String);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WebSource {
    Frame = crate::app::WebChanges::FRAME,
    Layout = crate::app::WebChanges::LAYOUT,
    Input = crate::app::WebChanges::INPUT,
    Viewport = crate::app::WebChanges::VIEWPORT,
    Window = crate::app::WebChanges::WINDOW,
    Clipboard = crate::app::WebChanges::CLIPBOARD,
    Performance = crate::app::WebChanges::PERFORMANCE,
}
#[derive(Clone, Copy)]
enum Schedule {
    Deadline(u64, bool),
    Timeout(u64, u8),
    Web(u8),
}

#[doc(hidden)]
#[derive(Default)]
pub struct Routes {
    pub deadlines: BTreeMap<usize, (u64, bool)>,
    pub web: BTreeMap<usize, u8>,
    pub script: u8,
}
impl Routes {
    pub fn interested(&self, changes: u8) -> bool {
        self.script & changes != 0 || self.web.values().any(|mask| mask & changes != 0)
    }
}

struct Route {
    owner: Arc<Key>,
    schedule: Option<Schedule>,
    waiting: bool,
    frame: bool,
    notification: Option<bool>,
}

#[derive(Default)]
struct Registry {
    next: usize,
    running: usize,
    slots: BTreeMap<usize, Route>,
    ready: VecDeque<usize>,
    frames: Vec<usize>,
}

/// Test-only snapshot. Live DOM objects never leave the worker.
#[doc(hidden)]
pub struct ScenarioEmission {
    pub module: usize,
    pub site: usize,
    pub key: String,
    pub name: String,
    pub args: Vec<crate::view::Scalar>,
    pub event_type: Option<String>,
}

struct ScenarioTrace {
    redact: bool,
    entries: Mutex<Vec<ScenarioEmission>>,
}

struct Shared {
    trace: std::sync::OnceLock<ScenarioTrace>,
    app: crate::app::Host,
    graphics: crate::graphics::GraphicsPort,
    registry: Mutex<Registry>,
    // Only the component worker enters a timer task. Synchronous component
    // events share its nesting level even when they reach another instance.
    timer_level: AtomicU8,
    dirty: AtomicBool,
    available: Condvar,
    wake: Box<dyn Fn() + Send + Sync>,
    // Last field: the close receipt covers destructors of retained callbacks.
    run: crate::teardown::Ticket,
}

/// Generated host endpoint. The UI transfers opaque IDs, never component state.
#[doc(hidden)]
#[derive(Clone)]
pub struct TaskPort(Arc<Shared>);

pub(crate) struct TimerScope {
    port: TaskPort,
    previous: u8,
}
impl Drop for TimerScope {
    fn drop(&mut self) {
        self.port
            .0
            .timer_level
            .store(self.previous, Ordering::Relaxed);
    }
}
impl Default for TaskPort {
    fn default() -> Self {
        Self::new(|| {})
    }
}
impl TaskPort {
    /// Called by the offline scenario runner before mounting the worker.
    #[doc(hidden)]
    pub fn enable_emission_trace(&self, redact: bool) {
        self.0.trace.get_or_init(|| ScenarioTrace {
            redact,
            entries: Mutex::default(),
        });
    }
    #[doc(hidden)]
    pub fn take_emission_trace(&self) -> Vec<ScenarioEmission> {
        self.0
            .trace
            .get()
            .map(|log| std::mem::take(&mut *log.entries.lock().unwrap()))
            .unwrap_or_default()
    }
    pub(crate) fn tracing_emissions(&self) -> bool {
        self.0.trace.get().is_some()
    }
    pub(crate) fn record_emission(&self, entry: impl FnOnce(bool) -> ScenarioEmission) {
        if let Some(log) = self.0.trace.get() {
            let mut entries = log.entries.lock().unwrap();
            // The extra entry signals overflow at the next CLI checkpoint.
            if entries.len() <= 256 {
                entries.push(entry(log.redact));
            }
        }
    }
    pub fn host(&self) -> &crate::app::Host {
        &self.0.app
    }
    pub fn graphics(&self) -> &crate::graphics::GraphicsPort {
        &self.0.graphics
    }
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(Shared {
            trace: Default::default(),
            run: Default::default(),
            graphics: Default::default(),
            app: Default::default(),
            registry: Mutex::default(),
            timer_level: AtomicU8::new(0),
            dirty: AtomicBool::new(false),
            available: Condvar::new(),
            wake: Box::new(wake),
        }))
    }
    fn register(&self, owner: &Arc<Key>, schedule: Option<Schedule>, job: bool) -> Outcome<usize> {
        let mut r = self.0.registry.lock().unwrap();
        if r.slots.len() >= MAX_SLOTS || (job && r.running >= MAX_RUNNING) {
            return Err(TaskError::Busy);
        }
        let id = r
            .next
            .checked_add(1)
            .filter(|x| *x as u64 <= MAX_ID)
            .ok_or(TaskError::Busy)?;
        r.next = id;
        r.slots.insert(
            id,
            Route {
                owner: owner.clone(),
                schedule,
                waiting: job,
                frame: schedule.is_none() && !job,
                notification: None,
            },
        );
        if job {
            r.running += 1;
        }
        if schedule.is_some() {
            self.0.dirty.store(true, Ordering::Release);
        }
        Ok(id)
    }
    pub(crate) fn notification(&self, owner: &Arc<Key>) -> Outcome<Notifier> {
        let id = self.register(owner, None, false)?;
        let mut registry = self.0.registry.lock().unwrap();
        let route = registry.slots.get_mut(&id).unwrap();
        route.frame = false;
        route.notification = Some(false);
        Ok(Notifier {
            shared: Arc::downgrade(&self.0),
            id,
        })
    }
    pub(crate) fn claim_notification(&self, id: usize) -> bool {
        self.0
            .registry
            .lock()
            .unwrap()
            .slots
            .get_mut(&id)
            .and_then(|r| r.notification.as_mut())
            .is_some_and(std::mem::take)
    }
    pub(crate) fn remove(&self, id: usize) {
        let mut r = self.0.registry.lock().unwrap();
        if let Some(route) = r.slots.remove(&id) {
            if route.frame {
                r.frames.retain(|&x| x != id);
            }
            if route.schedule.is_some() {
                self.0.dirty.store(true, Ordering::Release);
            }
            if route.waiting || route.notification.is_some() {
                r.ready.retain(|&x| x != id);
                self.0.available.notify_all();
            }
        }
    }
    /// Detach this presentation's requests before invoking any code.
    #[doc(hidden)]
    pub fn frame_batch(&self) -> Vec<usize> {
        std::mem::take(&mut self.0.registry.lock().unwrap().frames)
    }
    /// Restore an unaccepted batch ahead of requests for the next presentation.
    #[doc(hidden)]
    pub fn retry_frames(&self, mut batch: Vec<usize>) {
        let mut r = self.0.registry.lock().unwrap();
        batch.retain(|id| r.slots.get(id).is_some_and(|slot| slot.frame));
        batch.append(&mut r.frames);
        r.frames = batch;
    }
    pub(crate) fn frame_owner(&self, id: usize) -> Option<Arc<Key>> {
        let r = self.0.registry.lock().unwrap();
        let route = r.slots.get(&id)?;
        (route.frame).then(|| route.owner.clone())
    }
    fn finish(&self, id: usize) {
        let mut r = self.0.registry.lock().unwrap();
        r.running -= 1;
        if r.slots.get(&id).is_some_and(|route| route.waiting) {
            r.ready.push_back(id);
            drop(r);
            self.0.available.notify_all();
            (self.0.wake)();
        }
    }
    pub(crate) fn enter_timer(&self, level: u8) -> TimerScope {
        TimerScope {
            port: self.clone(),
            previous: self.0.timer_level.swap(level, Ordering::Relaxed),
        }
    }
    pub(crate) fn owner(&self, id: usize, scheduled: bool) -> Option<(Arc<Key>, u8)> {
        let r = self.0.registry.lock().unwrap();
        let route = r.slots.get(&id)?;
        let level = match route.schedule {
            Some(Schedule::Timeout(_, level)) => level,
            _ => 0,
        };
        (if scheduled {
            route.schedule.is_some()
        } else {
            route.waiting || route.notification == Some(true)
        })
        .then(|| (route.owner.clone(), level))
    }
    // An ordered job can be complete but still blocked by a preceding job.
    // Keep it charged to the slot limit until its callback has actually run.
    fn completed(&self, id: usize) {
        let mut r = self.0.registry.lock().unwrap();
        if let Some(route) = r.slots.get_mut(&id) {
            route.waiting = false;
            if route.schedule.take().is_some() {
                self.0.dirty.store(true, Ordering::Release);
            }
            r.ready.retain(|&x| x != id);
            self.0.available.notify_all();
        }
    }
    pub fn update_routes(&self, routes: &mut Routes) {
        if self.0.dirty.swap(false, Ordering::AcqRel) {
            let registry = self.0.registry.lock().unwrap();
            routes.web.clear();
            routes.deadlines.clear();
            for (&id, route) in &registry.slots {
                match route.schedule {
                    Some(Schedule::Deadline(ms, repeat)) => {
                        routes.deadlines.insert(id, (ms, repeat));
                    }
                    Some(Schedule::Timeout(ms, _)) => {
                        routes.deadlines.insert(id, (ms, false));
                    }
                    Some(Schedule::Web(mask)) => {
                        routes.web.insert(id, mask);
                    }
                    None => {}
                }
            }
        }
    }
    /// A deadline is only used by explicit offline checkpoints.
    pub fn next(&self, deadline: Option<Instant>) -> crate::Result<Option<usize>> {
        let mut r = self.0.registry.lock().unwrap();
        loop {
            if let Some(id) = r.ready.pop_front() {
                return Ok(Some(id));
            }
            let Some(end) = deadline else { return Ok(None) };
            if !r.slots.values().any(|route| route.waiting) {
                return Ok(None);
            }
            let remaining = end.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(crate::Error::Script(
                    "Background task checkpoint timed out".into(),
                ));
            }
            r = self.0.available.wait_timeout(r, remaining).unwrap().0;
        }
    }
}

/// A coalescing, thread-safe wake handle scoped to one mounted component.
/// Dropping the component or cancelling the task invalidates every clone.
#[derive(Clone)]
pub struct Notifier {
    shared: std::sync::Weak<Shared>,
    pub(crate) id: usize,
}
impl Notifier {
    /// True if queued or already pending. This does not acknowledge delivery.
    pub fn notify(&self) -> bool {
        let Some(shared) = self.shared.upgrade() else {
            return false;
        };
        let mut registry = shared.registry.lock().unwrap();
        let Some(pending) = registry
            .slots
            .get_mut(&self.id)
            .and_then(|r| r.notification.as_mut())
        else {
            return false;
        };
        if *pending {
            return true;
        }
        *pending = true;
        registry.ready.push_back(self.id);
        drop(registry);
        shared.available.notify_all();
        (shared.wake)();
        true
    }
}

type Apply<S> = Box<dyn FnOnce(&mut S, bool)>;
enum Callback<S> {
    Action(&'static str),
    Notify(Box<dyn FnMut(&mut S)>),
    Scheduled {
        repeat: bool,
        tick: Box<dyn FnMut(&mut S)>,
    },
    Job {
        token: Cancellation,
        timed_out: Option<bool>,
        apply: Apply<S>,
    },
}
struct Entry<S> {
    key: &'static str,
    callback: Callback<S>,
}

/// Injected into Rust actions as `&mut Tasks<State>`. Keys belong to one
/// mounted instance. Reordering or hiding a component preserves the scope.
pub struct Tasks<S> {
    port: TaskPort,
    owner: Arc<Key>,
    actions: &'static [&'static str],
    listener_actions: &'static [(&'static str, &'static str)],
    document: BTreeMap<&'static str, u64>,
    entries: BTreeMap<usize, Entry<S>>,
}

fn delay(ms: u64) -> Outcome<u64> {
    if ms == 0 || ms > i32::MAX as u64 {
        Err(TaskError::InvalidDelay)
    } else {
        Ok(ms)
    }
}
impl<S> Tasks<S> {
    #[doc(hidden)]
    pub fn owns_listener(&self, owner: &Arc<Key>) -> bool {
        Arc::ptr_eq(&self.owner, owner)
    }
    /// Resume inside this listener after HTML activation, including any rollback.
    /// Successful completion does not indicate whether the click was canceled.
    pub fn click(
        &mut self,
        node: &crate::web::Element,
        apply: impl FnOnce(&mut S, Result<(), crate::app::WebError>) + 'static,
    ) -> crate::Result<()>
    where
        S: 'static,
    {
        let event = crate::events::dom::Event::current()?;
        let owner = self.owner.clone();
        let dispatch = crate::ListenerDispatch::<crate::native_view::NativeView>::after_click(
            node,
            move |view, result| {
                view.resume_listener::<S>(&owner, move |state, _| {
                    apply(state, result.map(|_| ()));
                    Ok(Vec::new())
                })
            },
        )?;
        event.enqueue_dispatch(dispatch)
    }

    /// Return from the action after scheduling. The continuation runs inside
    /// the same event, with a fresh state borrow and dispatchEvent's result.
    pub fn dispatch_event(
        &mut self,
        node: &crate::web::Element,
        name: &str,
        detail: String,
        init: crate::events::EventInit,
        apply: impl FnOnce(&mut S, Result<bool, crate::app::WebError>) + 'static,
    ) -> crate::Result<()>
    where
        S: 'static,
    {
        let event = crate::events::dom::Event::current()?;
        let owner = self.owner.clone();
        let dispatch = crate::ListenerDispatch::<crate::native_view::NativeView>::custom(
            node,
            name,
            detail,
            init,
            move |view, accepted| {
                view.resume_listener::<S>(&owner, move |state, _| {
                    apply(state, accepted);
                    Ok(Vec::new())
                })
            },
        )?;
        event.enqueue_dispatch(dispatch)
    }

    pub fn host(&self) -> &crate::app::Host {
        self.port.host()
    }
    /// Sample on the existing component clock. Only changed values reach state.
    pub fn watch_host<T: PartialEq + Clone + 'static>(
        &mut self,
        key: &'static str,
        ms: u64,
        read: impl Fn(&crate::app::Host) -> Option<T> + 'static,
        mut update: impl FnMut(&mut S, Option<T>) + 'static,
    ) -> Outcome<()> {
        let host = self.host().clone();
        let mut last = crate::app::Changes::default();
        self.every(key, ms, move |state| {
            if let Some(value) = last.poll(read(&host)) {
                update(state, value)
            }
        })
    }
    pub fn pending(&self, key: &str) -> bool {
        self.entries.values().any(|e| e.key == key)
    }
    pub fn debounce(
        &mut self,
        key: &'static str,
        ms: u64,
        tick: impl FnOnce(&mut S) + 'static,
    ) -> Outcome<()> {
        self.after(key, ms, tick)
    }
    /// Trailing throttle. The first callback wins until the deadline.
    pub fn throttle(
        &mut self,
        key: &'static str,
        ms: u64,
        tick: impl FnOnce(&mut S) + 'static,
    ) -> Outcome<bool> {
        delay(ms)?;
        if self.pending(key) {
            return Ok(false);
        }
        self.after(key, ms, tick)?;
        Ok(true)
    }
    #[doc(hidden)]
    pub fn graphics(&self) -> &crate::graphics::GraphicsPort {
        self.port.graphics()
    }
    #[doc(hidden)]
    pub fn attach(port: &TaskPort, owner: &(String, String)) -> Self {
        Self {
            port: port.clone(),
            owner: Arc::new(owner.clone()),
            actions: &[],
            listener_actions: &[],
            document: BTreeMap::new(),
            entries: BTreeMap::new(),
        }
    }

    #[doc(hidden)]
    pub fn with_listener_actions(
        mut self,
        actions: &'static [(&'static str, &'static str)],
    ) -> Self {
        self.listener_actions = actions;
        self
    }
    /// Register a synchronous document listener owned by this component.
    /// Wheel listeners default to passive. Use listen_document_with_passive to override.
    /// Reusing the task key replaces the registration. Unmount cancels it.
    pub fn listen_document(
        &mut self,
        key: &'static str,
        event: &str,
        capture: bool,
        action: &'static str,
    ) -> Outcome<()> {
        let passive = ruvue_web::events::DEFAULT_PASSIVE_TYPES.contains(&event);
        self.listen_document_with_passive(key, event, capture, passive, action)
    }

    /// Register a document listener with an explicit passive flag.
    /// Use false to request cancellation of a cancelable wheel event.
    pub fn listen_document_with_passive(
        &mut self,
        key: &'static str,
        event: &str,
        capture: bool,
        passive: bool,
        action: &'static str,
    ) -> Outcome<()> {
        let kind = crate::events::Kind::parse(event).ok_or(TaskError::Unavailable)?;
        if !self.listener_actions.iter().any(|&(name, ty)| {
            name == action && ruvue_web::events::listener_accepts(kind.spec().interface, ty)
        }) {
            return Err(TaskError::Unavailable);
        }
        self.cancel(key);
        let id = self
            .host()
            .register_document_action(crate::app::DocumentAction {
                owner: self.owner.clone(),
                action,
                kind,
                capture,
                passive,
            });
        self.document.insert(key, id);
        Ok(())
    }
    pub fn cancel(&mut self, key: &str) {
        if let Some(id) = self.document.remove(key) {
            self.host().remove_document_action(id);
        }
        self.entries.retain(|&id, entry| {
            if entry.key != key {
                return true;
            }
            retire(&self.port, id, entry);
            false
        });
    }
    /// Register a worker-to-component signal. Put data into an application-owned
    /// queue before notifying and drain it on delivery. No polling is required.
    pub fn on_notify(
        &mut self,
        key: &'static str,
        callback: impl FnMut(&mut S) + 'static,
    ) -> Outcome<Notifier> {
        self.cancel(key);
        let notifier = self.port.notification(&self.owner)?;
        let id = notifier.id;
        self.entries.insert(
            id,
            Entry {
                key,
                callback: Callback::Notify(Box::new(callback)),
            },
        );
        Ok(notifier)
    }
    /// Run once after the next host frame. Reusing the key supersedes pending
    /// work. This callback is local to the component and needs no timer.
    pub fn after_frame(
        &mut self,
        key: &'static str,
        tick: impl FnOnce(&mut S) + 'static,
    ) -> Outcome<()> {
        self.cancel(key);
        let id = self.port.register(&self.owner, None, false)?;
        let mut tick = Some(tick);
        self.entries.insert(
            id,
            Entry {
                key,
                callback: Callback::Scheduled {
                    repeat: false,
                    tick: Box::new(move |s| {
                        if let Some(f) = tick.take() {
                            f(s)
                        }
                    }),
                },
            },
        );
        self.port.0.registry.lock().unwrap().frames.push(id);
        (self.port.0.wake)();
        Ok(())
    }
    pub fn after(
        &mut self,
        key: &'static str,
        ms: u64,
        tick: impl FnOnce(&mut S) + 'static,
    ) -> Outcome<()> {
        let mut tick = Some(tick);
        self.schedule(key, Schedule::Deadline(delay(ms)?, false), move |s| {
            if let Some(f) = tick.take() {
                f(s)
            }
        })
    }
    pub fn every(
        &mut self,
        key: &'static str,
        ms: u64,
        tick: impl FnMut(&mut S) + 'static,
    ) -> Outcome<()> {
        self.schedule(key, Schedule::Deadline(delay(ms)?, true), tick)
    }
    /// Run on the component worker when this window has Web results.
    /// Drain owned subscriptions here. Multiple changes can share one wake.
    pub fn on_web_ready(
        &mut self,
        key: &'static str,
        sources: &[WebSource],
        deliver: impl FnMut(&mut S) + 'static,
    ) -> Outcome<()> {
        let mask = if sources.is_empty() {
            u8::MAX
        } else {
            sources.iter().fold(0, |m, s| m | *s as u8)
        };
        self.schedule(key, Schedule::Web(mask), deliver)
    }
    fn schedule(
        &mut self,
        key: &'static str,
        schedule: Schedule,
        tick: impl FnMut(&mut S) + 'static,
    ) -> Outcome<()> {
        let repeat = !matches!(schedule, Schedule::Deadline(_, false));
        self.register_schedule(
            key,
            schedule,
            Callback::Scheduled {
                repeat,
                tick: Box::new(tick),
            },
        )
    }

    #[doc(hidden)]
    pub fn with_actions(mut self, actions: &'static [&'static str]) -> Self {
        self.actions = actions;
        self
    }

    /// Schedule a zero-argument component action with its props at delivery time.
    pub fn after_action(
        &mut self,
        key: &'static str,
        ms: u64,
        action: &'static str,
    ) -> Outcome<()> {
        if !self.actions.contains(&action) {
            return Err(TaskError::Unavailable);
        }
        self.register_schedule(
            key,
            Schedule::Deadline(delay(ms)?, false),
            Callback::Action(action),
        )
    }

    /// One-shot component action with HTML timer nesting. A zero delay uses
    /// the host's first positive tick. From the seventh nested timer the
    /// minimum is 4 ms. Regular task deadlines keep their requested delays.
    pub fn set_timeout_action(
        &mut self,
        key: &'static str,
        ms: u64,
        action: &'static str,
    ) -> Outcome<()> {
        if !self.actions.contains(&action) {
            return Err(TaskError::Unavailable);
        }
        let level = self.port.0.timer_level.load(Ordering::Relaxed);
        let ms = delay(ms.max(if level > 5 { 4 } else { 1 }))?;
        self.register_schedule(
            key,
            Schedule::Timeout(ms, level.saturating_add(1)),
            Callback::Action(action),
        )
    }

    #[doc(hidden)]
    pub fn take_action(&mut self, id: usize) -> Option<&'static str> {
        let Callback::Action(name) = self.entries.get(&id)?.callback else {
            return None;
        };
        self.port.remove(id);
        self.entries.remove(&id);
        Some(name)
    }

    fn register_schedule(
        &mut self,
        key: &'static str,
        schedule: Schedule,
        callback: Callback<S>,
    ) -> Outcome<()> {
        self.cancel(key);
        let id = self.port.register(&self.owner, Some(schedule), false)?;
        self.entries.insert(id, Entry { key, callback });
        Ok(())
    }

    /// Acquire font bytes off the UI thread. A newer task with the same key replaces this load.
    /// The receiving component chooses when to register the resulting face.
    pub fn load_font(
        &mut self,
        key: &'static str,
        family: String,
        source: String,
        manifest: impl FnOnce(&str) -> Option<crate::resources::FontAsset> + Send + 'static,
        apply: impl FnOnce(&mut S, Result<crate::web::FontFace, String>) + 'static,
    ) -> Outcome<()> {
        self.latest(
            key,
            None,
            move |cancel| crate::resources::font_face(family, &source, manifest, &cancel.0),
            move |state, outcome| {
                apply(
                    state,
                    outcome.unwrap_or_else(|e| Err(format!("Font task failed: {e:?}"))),
                )
            },
        )
    }

    /// Supersede earlier work for this key. The optional timeout is in ms.
    pub fn latest<T: Send + 'static>(
        &mut self,
        key: &'static str,
        timeout: Option<u64>,
        job: impl FnOnce(Cancellation) -> T + Send + 'static,
        apply: impl FnOnce(&mut S, Outcome<T>) + 'static,
    ) -> Outcome<()> {
        self.start(key, timeout, false, job, apply)
    }

    /// Run concurrently and apply results in submission order within this key.
    pub fn ordered<T: Send + 'static>(
        &mut self,
        key: &'static str,
        timeout: Option<u64>,
        job: impl FnOnce(Cancellation) -> T + Send + 'static,
        apply: impl FnOnce(&mut S, Outcome<T>) + 'static,
    ) -> Outcome<()> {
        self.start(key, timeout, true, job, apply)
    }

    fn start<T: Send + 'static>(
        &mut self,
        key: &'static str,
        timeout: Option<u64>,
        ordered: bool,
        job: impl FnOnce(Cancellation) -> T + Send + 'static,
        apply: impl FnOnce(&mut S, Outcome<T>) + 'static,
    ) -> Outcome<()> {
        let schedule = timeout
            .map(delay)
            .transpose()?
            .map(|ms| Schedule::Deadline(ms, false));
        if !ordered
            || self
                .entries
                .values()
                .any(|e| e.key == key && !matches!(e.callback, Callback::Job { .. }))
        {
            self.cancel(key);
        }
        let id = self.port.register(&self.owner, schedule, true)?;
        let token = Cancellation::default();
        let flag = token.clone();
        let session = Arc::downgrade(&self.port.0);
        let (tx, rx) = mpsc::sync_channel(1);
        let run = self.port.0.run.clone();
        run.job();
        let started = std::thread::Builder::new()
            .name("ruvue-task".into())
            .spawn(move || {
                let _run = run;
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(flag)))
                    .map_err(|_| TaskError::Panicked);
                let _ = tx.send(result);
                if let Some(shared) = session.upgrade() {
                    TaskPort(shared).finish(id);
                }
            });
        if started.is_err() {
            self.port.remove(id);
            self.port.finish(id);
            return Err(TaskError::Unavailable);
        }
        let apply = Box::new(move |s: &mut S, timed_out: bool| {
            let result = if timed_out {
                Err(TaskError::Timeout)
            } else {
                rx.try_recv().unwrap_or(Err(TaskError::Unavailable))
            };
            apply(s, result);
        });
        self.entries.insert(
            id,
            Entry {
                key,
                callback: Callback::Job {
                    token,
                    timed_out: None,
                    apply,
                },
            },
        );
        Ok(())
    }

    #[doc(hidden)]
    pub fn deliver(&mut self, state: &mut S, id: usize, scheduled: bool) -> bool {
        let Some(entry) = self.entries.get_mut(&id) else {
            return false;
        };
        let key = entry.key;
        match &mut entry.callback {
            Callback::Action(_) => return false,
            Callback::Notify(callback) => {
                if scheduled {
                    return false;
                }
                if !self.port.claim_notification(id) {
                    return false;
                }
                callback(state);
                return true;
            }
            Callback::Scheduled { repeat, tick } => {
                if !scheduled {
                    return false;
                }
                tick(state);
                if !*repeat {
                    self.port.remove(id);
                    self.entries.remove(&id);
                }
                return true;
            }
            Callback::Job {
                token, timed_out, ..
            } => {
                if timed_out.is_some() {
                    return false;
                }
                if scheduled {
                    token.cancel();
                }
                *timed_out = Some(scheduled);
                self.port.completed(id);
            }
        }
        let mut changed = false;
        while let Some((&first, entry)) = self.entries.iter().find(|(_, e)| e.key == key) {
            let Callback::Job {
                timed_out: Some(timeout),
                ..
            } = entry.callback
            else {
                break;
            };
            self.port.remove(first);
            if let Callback::Job { apply, .. } = self.entries.remove(&first).unwrap().callback {
                apply(state, timeout);
                changed = true;
            }
        }
        changed
    }
}
fn retire<S>(port: &TaskPort, id: usize, entry: &Entry<S>) {
    if let Callback::Job { token, .. } = &entry.callback {
        token.cancel();
    }
    port.remove(id);
}
impl<S> Drop for Tasks<S> {
    fn drop(&mut self) {
        for &id in self.document.values() {
            self.host().remove_document_action(id);
        }
        for (&id, entry) in &self.entries {
            retire(&self.port, id, entry);
        }
    }
}
