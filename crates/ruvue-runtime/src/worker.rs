//! Single-flight asynchronous transport for one mounted root.
use crate::{Error, Kind, Patch, Result, Value};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};

pub type Interrupt = Arc<dyn Fn() + Send + Sync>;
pub const MAX_EVENTS: usize = 1024;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
    Ordered,
    Latest,
    Accumulate,
}
struct Event {
    listener: Option<Box<crate::events::dom::Frame>>,
    origin: u64,
    input_origin: u64,
    name: Box<str>,
    args: Vec<Value>,
    inputs: Vec<(usize, u64, Value)>,
    policy: Policy,
}
fn accumulate(previous: &mut [Value], next: &[Value]) -> bool {
    if previous.len() != next.len()
        || !previous
            .iter()
            .zip(next)
            .all(|pair| matches!(pair,(Value::Number(a),Value::Number(b)) if (a+b).is_finite()))
    {
        return false;
    }
    for (a, b) in previous.iter_mut().zip(next) {
        if let (Value::Number(x), Value::Number(y)) = (a, b) {
            *x += y;
        }
    }
    true
}

fn size(v: &Value) -> usize {
    std::mem::size_of::<Value>()
        + if let Value::String(s) = v {
            s.capacity()
        } else {
            0
        }
}
type Output = Vec<(usize, u64, Value)>;
type Reply = Result<Output>;

/// Wall times for successful batches submitted with profiling on. Each submitted
/// batch contributes once, at receipt, even if some revisions are already stale.
/// Payload sizes count occupied scalar/tuple storage and UTF-8 content only.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorkerProfile {
    /// Submission to the start of processing on the worker thread.
    pub queue: Duration,
    /// Session turns, jobs and flushes, including synchronous host callbacks.
    pub execution: Duration,
    /// Other worker work, including profile bookkeeping and patch assembly.
    pub transfer: Duration,
    /// Reply ready to UI receipt. Includes any delay before polling.
    pub delivery: Duration,
    pub batches: usize,
    /// Events after queue coalescing.
    pub events: usize,
    pub input_bytes: usize,
    pub patch_entries: usize,
    pub patch_bytes: usize,
    /// Counts reported by instrumented binding evaluation sites.
    pub evaluated: usize,
    pub reused: usize,
    pub native: crate::native_view::NativeProfile,
}
impl WorkerProfile {
    fn record(&mut self, sample: Self) {
        self.queue += sample.queue;
        self.execution += sample.execution;
        self.transfer += sample.transfer;
        self.delivery += sample.delivery;
        self.batches += sample.batches;
        self.events += sample.events;
        self.input_bytes += sample.input_bytes;
        self.patch_entries += sample.patch_entries;
        self.patch_bytes += sample.patch_bytes;
        self.evaluated += sample.evaluated;
        self.reused += sample.reused;
        self.native += sample.native;
    }
}

fn text_len(v: &Value) -> usize {
    if let Value::String(s) = v { s.len() } else { 0 }
}
fn payload(entries: &[(usize, u64, Value)]) -> usize {
    std::mem::size_of_val(entries) + entries.iter().map(|(_, _, v)| text_len(v)).sum::<usize>()
}

#[derive(Default)]
struct Execution {
    active: AtomicBool,
    started: std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>,
}
struct Trace {
    stamp: Instant,
    stats: WorkerProfile,
    executing: Arc<Execution>,
}

impl Trace {
    fn new(events: &[Event], executing: &Arc<Execution>) -> Box<Self> {
        let stats = WorkerProfile {
            batches: 1,
            events: events.len(),
            input_bytes: events
                .iter()
                .map(|e| {
                    payload(&e.inputs)
                        + std::mem::size_of_val(e.args.as_slice())
                        + e.args.iter().map(text_len).sum::<usize>()
                })
                .sum(),
            ..Default::default()
        };
        Box::new(Self {
            stats,
            executing: executing.clone(),
            stamp: Instant::now(),
        })
    }
    fn start(&mut self) {
        let now = Instant::now();
        self.stats.queue = now.duration_since(self.stamp);
        self.stamp = now;
    }
    fn ready(&mut self, output: &Output) {
        self.stats.patch_entries = output.len();
        self.stats.patch_bytes = payload(output);
        let now = Instant::now();
        self.stats.transfer = now
            .duration_since(self.stamp)
            .saturating_sub(self.stats.execution);
        self.stamp = now;
    }
}

enum Message {
    Shutdown,
    Listener(
        Option<crate::app::Host>,
        u64,
        Box<crate::events::dom::Frame>,
        String,
        Vec<Value>,
        SyncSender<ListenerReply>,
    ),
    AuditInstances(SyncSender<Result<()>>),
    Commit,
    Events(Request),
    Reproject(
        Box<crate::view::Plan>,
        Arc<[Kind]>,
        Receiver<bool>,
        SyncSender<Result<()>>,
    ),
}
struct Request {
    events: Vec<Event>,
    trace: Option<Box<Trace>>,
}
type Response = Result<(Output, Option<Box<Trace>>, u64, bool)>;

struct Executing<'a>(&'a AtomicBool);
impl Drop for Executing<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// A mount token can outlive a root, but cannot address its replacement.
#[derive(Clone)]
pub struct InstanceId(Arc<AtomicBool>, u64);
impl InstanceId {
    pub fn is_closed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Worker-local view of the last settled outputs and latest native inputs.
pub struct Inputs {
    values: Rc<RefCell<Vec<Value>>>,
    interrupt: Arc<OnceLock<Interrupt>>,
    instance: InstanceId,
}
/// The worker's cancellation route, without retaining the initial UI mirror.
/// A mixed view can create its one engine long after its first publication.
pub struct ScriptCancellation {
    interrupt: Arc<OnceLock<Interrupt>>,
    instance: InstanceId,
}
impl ScriptCancellation {
    pub(crate) fn attach(&self, engine: &dyn crate::ScriptEngine) -> Result<()> {
        if let Some(cancel) = engine.interrupt() {
            self.interrupt.set(cancel).map_err(|_| Error::Busy)?;
        }
        // Register first: cancellation during construction must prevent eval.
        if self.instance.is_closed() {
            return Err(Error::Closed);
        }
        Ok(())
    }
    pub(crate) fn instance(&self) -> InstanceId {
        self.instance.clone()
    }
}
impl Inputs {
    pub(crate) fn into_script_cancellation(self) -> ScriptCancellation {
        ScriptCancellation {
            interrupt: self.interrupt,
            instance: self.instance,
        }
    }
    pub fn get(&self, index: usize) -> Result<Value> {
        self.values
            .borrow()
            .get(index)
            .cloned()
            .ok_or(Error::Closed)
    }
    pub fn instance(&self) -> &InstanceId {
        &self.instance
    }
    pub(crate) fn on_interrupt(&self, f: Interrupt) {
        let _ = self.interrupt.set(f);
    }
}

/// One behavior per root, created and dropped on its worker. Only projected
/// values cross the boundary. Private state need not implement Send or Clone.
pub trait Behavior {
    fn audit_instances(&self) -> Result<()> {
        Ok(())
    }
    fn pending_commit(&self) -> bool {
        false
    }
    fn after_commit(&mut self) -> Result<()> {
        Ok(())
    }
    /// Native projections publish a monotonic stamp. Zero retains VM batching.
    fn publication(&self) -> u64 {
        0
    }
    fn set_origin(&mut self, _origin: u64) {}
    fn finish_reproject(&mut self, _commit: bool) -> Result<()> {
        Ok(())
    }
    fn reproject(&mut self, _plan: &crate::view::Plan) -> Result<Patch> {
        Err(Error::Unsupported("This behavior cannot replace its view"))
    }
    fn edit(&mut self, _index: usize, _value: &Value) -> Result<()> {
        Ok(())
    }
    fn action(&mut self, name: &str, args: &[Value]) -> Result<()>;
    /// Yield an owned operation after releasing the component borrow.
    /// Resumption executes on this worker, inside the original event frame.
    #[doc(hidden)]
    fn take_listener_dispatch(&mut self) -> Option<ListenerDispatch<Self>>
    where
        Self: Sized,
    {
        None
    }
    fn settle(&mut self) -> Result<Patch>;
    /// Refresh routes between events without publishing transient lists.
    fn settle_intermediate(&mut self) -> Result<Patch> {
        self.settle()
    }
    fn unmount(&mut self) {}
    #[doc(hidden)]
    fn close_component(&mut self) -> Result<()> {
        self.unmount();
        Ok(())
    }
    fn begin_profile(&mut self) -> Result<()> {
        Ok(())
    }
    fn end_profile(&mut self) -> Result<(usize, usize)> {
        Ok((0, 0))
    }
    fn native_profile(&mut self) -> crate::native_view::NativeProfile {
        Default::default()
    }
}

struct Mounted<B: Behavior>(B, bool);
impl<B: Behavior> Drop for Mounted<B> {
    fn drop(&mut self) {
        if !self.1 {
            let cleanup =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.0.close_component()));
            match cleanup {
                Ok(Ok(())) => {}
                Ok(Err(error)) => crate::teardown::failure(format!("Unmount failed: {error}")),
                Err(_) => crate::teardown::failure("Unmount panicked".into()),
            }
        }
    }
}

struct Mirror {
    types: Arc<[Kind]>,
    values: Rc<RefCell<Vec<Value>>>,
    revisions: Vec<u64>,
    changed: Vec<bool>,
    // Only opted-in script array slots retain their pre-batch value.
    array_bases: std::collections::BTreeMap<usize, Option<String>>,
}
impl Mirror {
    fn accept(&mut self, patch: Patch, initial: bool) -> Result<()> {
        for (i, value) in &patch.entries {
            self.types
                .get(*i)
                .ok_or_else(|| Error::Type("Invalid output slot".into()))?
                .validate(value)?;
        }
        let mut values = self.values.borrow_mut();
        for (i, v) in patch.entries {
            // Blind writes skip the JS read. Compare on the worker before cloning
            // payloads into the reply. Never clear a pending change from an earlier
            // event, and preserve the observable distinction between +0 and -0.
            if !initial
                && match (&values[i], &v) {
                    (Value::Number(a), Value::Number(b)) => a.to_bits() == b.to_bits(),
                    (a, b) => a == b,
                }
            {
                continue;
            }
            if let Some(base) = self.array_bases.get_mut(&i) {
                if matches!(&v,Value::String(s) if s.starts_with('\0')) {
                    return Err(Error::Type("Invalid serialized array".into()));
                }
                if !initial
                    && !self.changed[i]
                    && self.revisions[i] == 0
                    && let Value::String(old) = &mut values[i]
                {
                    *base = Some(std::mem::take(old));
                }
            }
            values[i] = v;
            self.changed[i] = true;
        }
        Ok(())
    }
    fn output(&mut self) -> Reply {
        let values = self.values.borrow();
        let cost: usize = self
            .changed
            .iter()
            .zip(values.iter())
            .filter(|(dirty, _)| **dirty)
            .map(|(_, v)| size(v) + 16)
            .sum();
        if cost > MAX_BYTES {
            if std::env::var("RUVUE_TRACE").as_deref() == Ok("1") {
                eprintln!("Ruvue worker output rejected: {cost} bytes, limit {MAX_BYTES}");
            }
            return Err(Error::Busy);
        }
        drop(values);
        Ok(self.take_output())
    }
    fn flush(
        &mut self,
        s: &mut impl Behavior,
        trace: Option<&mut Trace>,
        last: bool,
    ) -> Result<()> {
        let start = trace.as_ref().map(|_| Instant::now());
        let patch = if last {
            s.settle()?
        } else {
            s.settle_intermediate()?
        };
        if let (Some(t), Some(start)) = (trace, start) {
            t.stats.execution += start.elapsed();
        }
        self.accept(patch, false)?;
        Ok(())
    }
    fn run(&mut self, s: &mut impl Behavior, request: Request, stop: &AtomicBool) -> Response {
        let Request { events, mut trace } = request;
        if let Some(t) = trace.as_mut() {
            t.start();
            s.begin_profile()?;
        }
        for (index, event) in events.into_iter().enumerate() {
            if stop.load(Ordering::Acquire) {
                return Err(Error::Closed);
            }
            // Later events in one native batch must see removals and reorders.
            if (index > 0 && s.publication() != 0) || !event.inputs.is_empty() {
                self.flush(s, trace.as_deref_mut(), false)?;
            }
            if !event.inputs.is_empty() {
                s.set_origin(event.input_origin);
                for (i, _, v) in &event.inputs {
                    s.edit(*i, v)?;
                }
                let mut values = self.values.borrow_mut();
                for (i, revision, v) in event.inputs {
                    values[i] = v;
                    if let Some(base) = self.array_bases.get_mut(&i) {
                        *base = None
                    }
                    self.revisions[i] = revision;
                    self.changed[i] = false;
                }
            }
            s.set_origin(event.origin);
            let invoke = || match event.listener {
                Some(frame) => frame.run(|| s.action(&event.name, &event.args)).map(|_| ()),
                None => s.action(&event.name, &event.args),
            };
            if let Some(t) = trace.as_mut() {
                let start = Instant::now();
                t.executing.active.store(true, Ordering::Release);
                let _guard = Executing(&t.executing.active);
                let callback = t.executing.started.lock().unwrap().take();
                if let Some(started) = callback {
                    started()
                }
                invoke()?;
                t.stats.execution += start.elapsed();
            } else {
                invoke()?;
            }
        }
        self.flush(s, trace.as_deref_mut(), true)?;
        let output = self.output()?;
        if let Some(t) = trace.as_mut() {
            (t.stats.evaluated, t.stats.reused) = s.end_profile()?;
            t.stats.native = s.native_profile();
            t.ready(&output);
        }
        Ok((output, trace, s.publication(), s.pending_commit()))
    }
}

/// UI-owned endpoint. Queue edits before the event that observed them.
pub struct Worker {
    visible_origin: Arc<std::sync::atomic::AtomicU64>,
    listening: Arc<AtomicBool>,
    validating: Arc<AtomicBool>,
    pending_commit: bool,
    commit_rounds: u8,
    publication: u64,
    input_origin: u64,
    tx: SyncSender<Message>,
    rx: Receiver<Response>,
    executing: Option<Arc<Execution>>,
    profile: WorkerProfile,
    profiled_submissions: u64,
    stop: Arc<AtomicBool>,
    interrupt: Arc<OnceLock<Interrupt>>,
    types: Arc<[Kind]>,
    revisions: Vec<u64>,
    inputs: Vec<(usize, u64, Value)>,
    events: Vec<Event>,
    bytes: usize,
    busy: bool,
}
// Answer bounded document queries while the UI waits for a synchronous listener.
// No Scene crosses threads and no nested dispatch can run through this channel.
use crate::app::{WebOp, WebValue};
mod arrays;
mod nested;
pub use nested::ListenerDispatch;
enum ListenerReply {
    Yield(u64, Box<WebOp>, SyncSender<nested::Turn>),
    Done(Result<crate::events::dom::Decision>),
    Query(u64, Box<WebOp>, SyncSender<WebValue>),
}
type QueryHandler = std::rc::Rc<dyn Fn(u64, WebOp) -> WebValue>;
type ReplyPort = (crate::app::Host, SyncSender<ListenerReply>, u64);
thread_local! {static REPLY:RefCell<Option<ReplyPort>>=const {RefCell::new(None)};}
struct ReplyScope(Option<ReplyPort>);
impl Drop for ReplyScope {
    fn drop(&mut self) {
        REPLY.with(|r| r.replace(self.0.take()));
    }
}
pub(crate) fn listener_element(instance: u64, identity: u64) -> Option<crate::app::WebElement> {
    REPLY.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|port| port.2 == identity)
            .map(|port| port.0.node(instance))
    })
}
pub(crate) fn listener_query(
    host: &crate::app::Host,
    target: u64,
    op: WebOp,
) -> std::result::Result<WebValue, WebOp> {
    REPLY.with(|r| {
        let slot = r.borrow();
        let Some((owner, reply, _)) = slot.as_ref() else {
            return Err(op);
        };
        if !owner.same_document(host) {
            return Err(op);
        }
        let (tx, rx) = mpsc::sync_channel(1);
        Ok(
            if reply
                .send(ListenerReply::Query(target, Box::new(op), tx))
                .is_ok()
            {
                rx.recv().unwrap_or(WebValue::Missing)
            } else {
                WebValue::Missing
            },
        )
    })
}
#[derive(Clone)]
#[doc(hidden)]
pub struct ListenerPort {
    query: Option<(crate::app::Host, QueryHandler)>,
    tx: SyncSender<Message>,
    visible_origin: Arc<std::sync::atomic::AtomicU64>,
    listening: Arc<AtomicBool>,
    validating: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    owner: std::thread::ThreadId,
}
impl ListenerPort {
    /// The behavior is awaiting this document's synchronous Web operation.
    pub fn serving_request(&self) -> bool {
        self.listening.load(Ordering::Acquire)
            || self
                .query
                .as_ref()
                .is_some_and(|(host, _)| host.serving_request())
    }
    pub fn with_document(
        mut self,
        host: crate::app::Host,
        f: impl Fn(u64, WebOp) -> WebValue + 'static,
    ) -> Self {
        self.query = Some((host, std::rc::Rc::new(f)));
        self
    }
    pub fn invoke(
        &self,
        frame: crate::events::dom::Frame,
        name: impl Into<String>,
        args: Vec<Value>,
    ) -> Result<crate::events::dom::Decision> {
        if self.stopped.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        // Reprojection parks the worker until the UI acknowledges the candidate.
        if self.serving_request()
            || self.validating.load(Ordering::Acquire)
            || std::thread::current().id() != self.owner
        {
            return Err(Error::Busy);
        }
        // A document query may enter another port for this same worker.
        // Its behavior is still borrowed until Done, even across documents.
        struct Listening<'a>(&'a AtomicBool);
        impl Drop for Listening<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        if self.listening.swap(true, Ordering::AcqRel) {
            return Err(Error::Busy);
        }
        let _guard = Listening(&self.listening);
        let (tx, rx) = mpsc::sync_channel(1);
        // The worker can finish one submitted batch without a UI acknowledgement.
        // Wait for that slot instead of dropping an input edge under load.
        let request = Message::Listener(
            self.query.as_ref().map(|(host, _)| host.clone()),
            self.visible_origin.load(Ordering::Acquire),
            Box::new(frame),
            name.into(),
            args,
            tx,
        );
        nested::send(self, request)?;
        loop {
            match rx.recv().map_err(|_| Error::Closed)? {
                ListenerReply::Yield(target, op, channel) => {
                    nested::route(self, target, *op, channel)?;
                }
                ListenerReply::Done(result) => return result,
                ListenerReply::Query(target, op, tx) => {
                    let value = self
                        .query
                        .as_ref()
                        .map_or(WebValue::Missing, |(_, handler)| handler(target, *op));
                    let _ = tx.send(value);
                }
            }
        }
    }
}
impl Worker {
    #[doc(hidden)]
    pub fn listener_port(&self) -> ListenerPort {
        ListenerPort {
            query: None,
            tx: self.tx.clone(),
            visible_origin: self.visible_origin.clone(),
            listening: self.listening.clone(),
            validating: self.validating.clone(),
            stopped: self.stop.clone(),
            owner: std::thread::current().id(),
        }
    }

    pub fn mount<B: Behavior + 'static>(
        factory: impl FnOnce(Inputs) -> Result<(B, Patch)> + Send + 'static,
        types: &[Kind],
        initial: Vec<Value>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        Self::mount_arrays(factory, types, initial, wake, Vec::new())
    }
    pub(crate) fn mount_arrays<B: Behavior + 'static>(
        factory: impl FnOnce(Inputs) -> Result<(B, Patch)> + Send + 'static,
        types: &[Kind],
        initial: Vec<Value>,
        wake: impl Fn() + Send + 'static,
        arrays: Vec<usize>,
    ) -> Result<Self> {
        if arrays
            .iter()
            .any(|&i| !matches!(types.get(i), Some(Kind::String)))
        {
            return Err(Error::Closed);
        }
        if initial.iter().map(size).sum::<usize>() > MAX_BYTES {
            return Err(Error::Busy);
        }
        if initial.len() != types.len() {
            return Err(Error::Type("Invalid snapshot length".into()));
        }
        for (ty, v) in types.iter().zip(&initial) {
            ty.validate(v)?;
        }
        let (tx, requests) = mpsc::sync_channel(1);
        let (replies, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let interrupt = Arc::new(OnceLock::new());
        let handle = interrupt.clone();
        let worker_types: Arc<[Kind]> = types.into();
        let cancelled = stop.clone();
        let run_ticket = crate::teardown::Ticket::default();
        std::thread::Builder::new()
            .name("ruvue-component".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                run_ticket.install();
                let send = |reply| {
                    if replies.send(reply).is_err() {
                        return false;
                    }
                    wake();
                    true
                };
                let run = || -> Result<()> {
                    if cancelled.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    let types = worker_types;
                    let mut mirror = Mirror {
                        types: types.clone(),
                        values: Rc::new(RefCell::new(initial)),
                        revisions: vec![0; types.len()],
                        changed: vec![false; types.len()],
                        array_bases: arrays.into_iter().map(|i| (i, None)).collect(),
                    };
                    let (behavior, patch) = factory(Inputs {
                        values: mirror.values.clone(),
                        interrupt: handle,
                        instance: InstanceId(cancelled.clone(), 1),
                    })?;
                    let mut root = Mounted(behavior, Default::default());
                    mirror.accept(patch, true)?;
                    if !send(Ok((
                        mirror.output()?,
                        None,
                        root.0.publication(),
                        root.0.pending_commit(),
                    ))) {
                        return Ok(());
                    }
                    while let Ok(batch) = requests.recv() {
                        if cancelled.load(Ordering::Acquire) {
                            break;
                        }
                        let batch = match batch {
                            Message::Shutdown => break,
                            message @ Message::Listener(..) => {
                                nested::run(&mut root.0, &mut mirror, message, 0);
                                continue;
                            }
                            Message::AuditInstances(reply) => {
                                let _ = reply.send(root.0.audit_instances());
                                continue;
                            }
                            Message::Commit => {
                                root.0.after_commit()?;
                                mirror.flush(&mut root.0, None, true)?;
                                if !send(Ok((
                                    mirror.output()?,
                                    None,
                                    root.0.publication(),
                                    root.0.pending_commit(),
                                ))) {
                                    break;
                                }
                                continue;
                            }
                            Message::Events(batch) => batch,
                            Message::Reproject(plan, types, decision, finished) => {
                                let result = (|| {
                                    let patch = root.0.reproject(&plan)?;
                                    let mut next = Mirror {
                                        types: types.clone(),
                                        values: Rc::new(RefCell::new(vec![
                                            Value::Undefined;
                                            types.len()
                                        ])),
                                        revisions: vec![0; types.len()],
                                        changed: vec![false; types.len()],
                                        array_bases: Default::default(),
                                    };
                                    next.accept(patch, true)?;
                                    let output = next.output()?;
                                    Ok((output, next))
                                })();
                                match result {
                                    Ok((output, next)) => {
                                        if !send(Ok((
                                            output,
                                            None,
                                            root.0.publication(),
                                            root.0.pending_commit(),
                                        ))) {
                                            break;
                                        }
                                        let commit = decision.recv().unwrap_or(false);
                                        let cleanup = root.0.finish_reproject(commit);
                                        let _ = finished.send(cleanup.clone());
                                        cleanup?;
                                        if commit {
                                            mirror = next;
                                        }
                                    }
                                    Err(e) => {
                                        root.0.finish_reproject(false).map_err(|failure| {
                                            Error::Script(format!(
                                                "Projection failed: {e}; rollback failed: {failure}"
                                            ))
                                        })?;
                                        if !send(Err(e)) {
                                            break;
                                        }
                                    }
                                }
                                continue;
                            }
                        };
                        let out = mirror.run(&mut root.0, batch, &cancelled)?;
                        if !send(Ok(out)) {
                            break;
                        }
                    }
                    root.1 = true;
                    root.0.close_component()
                };
                let closed = cancelled.clone();
                if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                    .unwrap_or_else(|_| Err(Error::Script("Component worker panicked".into())))
                {
                    closed.store(true, Ordering::Release);
                    send(Err(e));
                }
            })
            .map_err(|e| Error::Script(e.to_string()))?;
        Ok(Self {
            visible_origin: Arc::new(std::sync::atomic::AtomicU64::new(1)),
            listening: Arc::default(),
            validating: Arc::default(),
            publication: 1,
            pending_commit: false,
            commit_rounds: 0,
            input_origin: 1,
            tx,
            rx,
            stop,
            executing: None,
            profile: WorkerProfile::default(),
            profiled_submissions: 0,
            interrupt,
            types: types.into(),
            revisions: vec![0; types.len()],
            inputs: vec![],
            events: vec![],
            bytes: 0,
            busy: true,
        })
    }
    pub fn instance(&self) -> InstanceId {
        InstanceId(self.stop.clone(), self.publication)
    }
    /// Deliver delayed work only to the root that requested it.
    pub fn push_to(
        &mut self,
        target: &InstanceId,
        name: &str,
        args: Vec<Value>,
        policy: Policy,
    ) -> Result<()> {
        if !Arc::ptr_eq(&target.0, &self.stop) {
            return Err(Error::Closed);
        }
        self.enqueue(name, args, policy, target.1)
    }
    pub fn edit(&mut self, i: usize, v: Value) -> Result<()> {
        self.types.get(i).ok_or(Error::Closed)?.validate(&v)?;
        if self.stop.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        let revision = &mut self.revisions[i];
        *revision += 1;
        let n = size(&v) + 16;
        if self.bytes + n > MAX_BYTES {
            self.cancel();
            return Err(Error::Busy);
        }
        self.bytes += n;
        if self.inputs.is_empty() {
            self.input_origin = self.publication;
        }
        self.inputs.push((i, *revision, v));
        Ok(())
    }
    /// Ordered final notification after native routing, with no outstanding
    /// propagation or default-action decision. Retain the actual event scope.
    #[doc(hidden)]
    pub fn push_notification(
        &mut self,
        name: &str,
        args: Vec<Value>,
        frame: Box<crate::events::dom::Frame>,
    ) -> Result<()> {
        let bytes = frame.notification_bytes().ok_or(Error::Busy)?;
        if self.bytes + bytes + name.len() + args.iter().map(size).sum::<usize>() > MAX_BYTES {
            return Err(Error::Busy);
        }
        self.push(name, args, Policy::Ordered)?;
        self.bytes += bytes;
        self.events.last_mut().expect("ordered event").listener = Some(frame);
        Ok(())
    }
    pub fn push(&mut self, name: &str, args: Vec<Value>, policy: Policy) -> Result<()> {
        self.enqueue(name, args, policy, self.publication)
    }
    fn enqueue(&mut self, name: &str, args: Vec<Value>, policy: Policy, origin: u64) -> Result<()> {
        if self.stop.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        let cost = name.len() + args.iter().map(size).sum::<usize>();
        if policy != Policy::Ordered
            && self.inputs.is_empty()
            && let Some(last) = self.events.last_mut()
            && last.name.as_ref() == name
            && last.policy == policy
            && last.origin == origin
        {
            if policy == Policy::Latest {
                let bytes =
                    self.bytes - last.name.len() - last.args.iter().map(size).sum::<usize>() + cost;
                if bytes > MAX_BYTES {
                    return Err(Error::Busy);
                }
                self.bytes = bytes;
                last.args = args;
                return Ok(());
            }
            if policy == Policy::Accumulate && accumulate(&mut last.args, &args) {
                return Ok(());
            }
        }
        if self.events.len() >= MAX_EVENTS || self.bytes + cost > MAX_BYTES {
            return Err(Error::Busy);
        }
        self.bytes += cost;
        self.events.push(Event {
            listener: None,
            origin,
            input_origin: self.input_origin,
            name: name.into(),
            args,
            inputs: std::mem::take(&mut self.inputs),
            policy,
        });
        Ok(())
    }
    /// Watch-only observation after a local style commit. No VM reprojection.
    pub fn audit_style_commit(&self) -> Result<()> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx
            .try_send(Message::AuditInstances(tx))
            .map_err(|_| Error::Closed)?;
        rx.recv_timeout(Duration::from_secs(2))
            .map_err(|_| Error::Closed)?
    }
    /// Development only. Rebind between batches on the original component worker.
    pub fn reproject(&mut self, plan: &crate::view::Plan, types: &[Kind]) -> Result<Output> {
        self.try_reproject(plan, types, |_| Ok(()))
    }
    /// Validate the candidate on the UI thread before retiring any old instances.
    pub fn try_reproject(
        &mut self,
        plan: &crate::view::Plan,
        types: &[Kind],
        validate: impl FnOnce(&Output) -> Result<()>,
    ) -> Result<Output> {
        if self.busy || self.pending_commit || !self.events.is_empty() || !self.inputs.is_empty() {
            return Err(Error::Busy);
        }
        let (ack, decision) = mpsc::sync_channel(1);
        let (finished, receipt) = mpsc::sync_channel(1);
        self.tx
            .try_send(Message::Reproject(
                Box::new(plan.clone()),
                types.into(),
                decision,
                finished,
            ))
            .map_err(|_| Error::Closed)?;
        let (values, _, publication, pending_commit) =
            self.rx.recv_timeout(Duration::from_secs(2)).map_err(|_| {
                self.cancel();
                Error::Closed
            })??;
        struct Validation<'a>(&'a AtomicBool);
        impl Drop for Validation<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release)
            }
        }
        self.validating.store(true, Ordering::Release);
        let guard = Validation(&self.validating);
        let checked = validate(&values);
        drop(guard);
        ack.send(checked.is_ok()).map_err(|_| Error::Closed)?;
        // The candidate is provisional until commit or rollback has completed.
        if let Err(error) = receipt
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or(Err(Error::Closed))
        {
            self.cancel();
            return Err(Error::Script(format!("Projection cleanup failed: {error}")));
        }
        checked?;
        self.publication = publication;
        self.visible_origin.store(publication, Ordering::Release);
        self.pending_commit = pending_commit;
        self.types = types.into();
        self.revisions = vec![0; types.len()];
        Ok(values)
    }
    pub fn pending_commit(&self) -> bool {
        self.pending_commit
    }
    /// Acknowledge a successfully synchronized view. Hooks run on the owning worker.
    pub fn commit_view(&mut self) -> Result<bool> {
        if !self.pending_commit {
            return Ok(false);
        }
        if self.busy {
            return Err(Error::Busy);
        }
        if self.commit_rounds >= 64 {
            return Err(Error::Script(
                "Lifecycle updates did not settle after 64 commits".into(),
            ));
        }
        self.tx
            .try_send(Message::Commit)
            .map_err(|_| Error::Closed)?;
        self.pending_commit = false;
        self.commit_rounds += 1;
        self.busy = true;
        Ok(true)
    }
    pub fn submit(&mut self) -> Result<()> {
        if self.pending_commit {
            return Err(Error::Busy);
        }
        if self.stop.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        if !self.busy && !self.events.is_empty() {
            let events = std::mem::take(&mut self.events);
            let trace = self
                .executing
                .as_ref()
                .map(|flag| Trace::new(&events, flag));
            self.tx
                .try_send(Message::Events(Request { events, trace }))
                .map_err(|_| Error::Closed)?;
            if self.executing.is_some() {
                self.profiled_submissions += 1;
            }
            self.bytes = self.inputs.iter().map(|(_, _, v)| size(v) + 16).sum();
            self.busy = true;
        }
        Ok(())
    }
    /// Enable counters for subsequent submissions. The initial mount is excluded.
    /// Changing this setting does not cancel or reclassify in-flight batches.
    pub fn set_profiling(&mut self, enabled: bool) {
        if enabled {
            self.executing.get_or_insert_with(Default::default);
        } else {
            self.executing = None;
        }
    }
    /// Arm a one-shot wake before submitting a profiled action.
    pub fn on_profile_start(&self, wake: impl FnOnce() + Send + 'static) {
        let state = self.executing.as_ref().expect("Profiling disabled");
        *state.started.lock().unwrap() = Some(Box::new(wake));
    }
    /// True while a profiled handler or its jobs are executing. This is a
    /// point-in-time observation, not a guarantee about subsequent progress.
    pub fn is_executing(&self) -> bool {
        self.executing
            .as_ref()
            .is_some_and(|f| f.active.load(Ordering::Acquire))
    }
    /// Monotonic count of successfully enqueued, profiled event batches on this worker.
    /// Unlike take_profile, this includes in-flight events and never resets on read.
    pub fn profiled_submissions(&self) -> u64 {
        self.profiled_submissions
    }

    /// Drain profiling totals since the previous read.
    pub fn take_profile(&mut self) -> WorkerProfile {
        std::mem::take(&mut self.profile)
    }
    pub fn busy(&self) -> bool {
        self.busy
    }
    pub fn queued(&self) -> usize {
        self.events.len()
    }
    pub fn poll(&mut self) -> Result<Option<Output>> {
        if !self.busy {
            return Ok(None);
        }
        match self.rx.try_recv() {
            Ok(r) => self.finish(r).map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(_) => Err(Error::Closed),
        }
    }
    /// Blocking checkpoint for tests and offline rendering only.
    pub fn checkpoint(&mut self, limit: Duration) -> Result<Output> {
        if !self.busy {
            return Ok(vec![]);
        }
        let reply = self.rx.recv_timeout(limit).map_err(|_| {
            self.cancel();
            Error::Script("Script checkpoint failed or timed out".into())
        })?;
        self.finish(reply)
    }
    fn finish(&mut self, r: Response) -> Reply {
        self.busy = false;
        let (mut values, trace, publication, pending_commit) = r?;
        self.pending_commit = pending_commit;
        if !pending_commit {
            self.commit_rounds = 0;
        }
        self.publication = publication;
        self.visible_origin.store(publication, Ordering::Release);
        if let Some(mut t) = trace {
            t.stats.delivery = t.stamp.elapsed();
            self.profile.record(t.stats);
        }
        values.retain(|(i, v, _)| self.revisions[*i] == *v);
        Ok(values)
    }
    /// Terminal, bounded close for a host after its UI loop exits. Leave the
    /// script session live for unmount hooks unless cancellation is necessary.
    /// Drop and cancel remain nonblocking for ordinary ownership changes.
    pub fn shutdown(&mut self, limit: Duration) -> Result<()> {
        let start = Instant::now();
        let mut result = Ok(());
        if !self.stop.load(Ordering::Acquire)
            && let Err(mpsc::TrySendError::Full(_)) = self.tx.try_send(Message::Shutdown)
        {
            self.cancel();
            result = Err(Error::Script(
                "Shutdown queue full, forced cancellation may skip hooks".into(),
            ));
        }
        loop {
            // Drain outstanding replies without publishing them. The only
            // sender belongs to the worker and outlives its mounted root.
            match self.rx.recv_timeout(limit.saturating_sub(start.elapsed())) {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => result = Err(error),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.stop.store(true, Ordering::Release);
                    self.busy = false;
                    return result;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.cancel();
                    return Err(Error::Script("Component shutdown timed out".into()));
                }
            }
        }
    }
    pub fn cancel(&self) {
        if self.stop.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.tx.try_send(Message::Events(Request {
            events: Vec::new(),
            trace: None,
        }));
        if let Some(stop) = self.interrupt.get() {
            stop()
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel()
    }
}

#[cfg(test)]
#[test]
fn shutdown_with_a_full_request_slot_cannot_acknowledge_clean_teardown() {
    struct Empty;
    impl Behavior for Empty {
        fn action(&mut self, _: &str, _: &[Value]) -> Result<()> {
            Ok(())
        }
        fn settle(&mut self) -> Result<Patch> {
            Ok(Patch::default())
        }
    }
    let (started, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let mut worker = Worker::mount(
        move |inputs| {
            inputs.on_interrupt(Arc::new(move || {
                let _ = release.send(());
            }));
            started.send(()).unwrap();
            wait.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok((Empty, Patch::default()))
        },
        &[],
        vec![],
        || {},
    )
    .unwrap();
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(worker.tx.try_send(Message::Commit).is_ok());
    let error = worker.shutdown(Duration::from_secs(5)).unwrap_err();
    assert!(error.to_string().contains("queue full"), "{error}");
    assert!(worker.instance().is_closed());
}

#[test]
fn document_query_blocks_only_its_worker_until_callback_returns() {
    use crate::events::{Data, Event as DomEvent, Kind as DomKind, Options, Pointer, Router};
    use std::cell::Cell;
    struct Sender(
        crate::app::Host,
        std::collections::VecDeque<ListenerDispatch<Self>>,
    );
    impl Behavior for Sender {
        fn action(&mut self, name: &str, _: &[Value]) -> Result<()> {
            if name == "cancel" {
                crate::events::dom::PointerEvent::current()?.prevent_default();
            }
            if name == "outer" {
                let node = self.0.node(1);
                assert!(node.is_connected());
                for name in ["first", "second"] {
                    assert!(node.is_connected());
                    self.1.push_back(ListenerDispatch::<Self>::custom(
                        &node,
                        name,
                        String::new(),
                        crate::events::EventInit {
                            bubbles: true,
                            ..Default::default()
                        },
                        |_, result| {
                            assert_eq!(result, Ok(true));
                            Ok(())
                        },
                    )?);
                }
            }
            Ok(())
        }
        fn take_listener_dispatch(&mut self) -> Option<ListenerDispatch<Self>> {
            self.1.pop_front()
        }
        fn settle(&mut self) -> Result<Patch> {
            Ok(Patch::default())
        }
    }
    let host = crate::app::Host::default();
    let mounted = host.clone();
    let mut worker = Worker::mount(
        move |_| Ok((Sender(mounted, Default::default()), Patch::default())),
        &[],
        vec![],
        || {},
    )
    .unwrap();
    worker.checkpoint(Duration::from_secs(5)).unwrap();
    let mut independent = Worker::mount(
        |_| {
            Ok((
                Sender(crate::app::Host::default(), Default::default()),
                Patch::default(),
            ))
        },
        &[],
        vec![],
        || {},
    )
    .unwrap();
    independent.checkpoint(Duration::from_secs(5)).unwrap();
    let cancel = independent.listener_port();
    let other = worker.listener_port();
    let nested = Router::default();
    let leaf = nested.mount(None).unwrap();
    let busy = Rc::new(Cell::new(false));
    let flag = busy.clone();
    nested
        .listen(leaf, DomKind::Click, Options::default(), move |r, c| {
            flag.set(match other.invoke(r.listener_frame(c), "nested", vec![]) {
                Ok(_) => false,
                Err(Error::Busy) => true,
                Err(err) => panic!("unexpected listener error {err:?}"),
            });
            cancel
                .invoke(r.listener_frame(c), "cancel", vec![])
                .unwrap()
                .apply(c);
        })
        .unwrap();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let log = calls.clone();
    let observed = Rc::new(Cell::new(0));
    let hits = observed.clone();
    let sibling = worker.listener_port();
    let click = || {
        DomEvent::new(
            DomKind::Click,
            Data::Pointer(Pointer::default()),
            true,
            true,
        )
        .unwrap()
    };
    let port = worker.listener_port().with_document(host, move |_, op| {
        match op {
            WebOp::Connected => {
                // Avoid a blocking send if the query guard is missing.
                if sibling.serving_request() {
                    assert!(!nested.dispatch_event(leaf, &click()).unwrap());
                    assert!(busy.get());
                    hits.set(hits.get() + 1);
                }
            }
            WebOp::Dispatch(name, ..) => {
                assert!(!sibling.serving_request());
                assert!(!nested.dispatch_event(leaf, &click()).unwrap());
                assert!(!busy.get());
                log.borrow_mut().push(name);
            }
            _ => unreachable!(),
        }
        WebValue::Bool(true)
    });
    let tree = Router::default();
    let el = tree.mount(None).unwrap();
    tree.listen(el, DomKind::Click, Options::default(), move |r, c| {
        port.invoke(r.listener_frame(c), "outer", vec![])
            .unwrap()
            .apply(c);
    })
    .unwrap();
    tree.dispatch(el, &click()).unwrap();
    assert_eq!(&*calls.borrow(), &["first", "second"]);
    assert_eq!(observed.get(), 3);
    independent.shutdown(Duration::from_secs(5)).unwrap();
    worker.shutdown(Duration::from_secs(5)).unwrap();
}
