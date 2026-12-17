//! Single-flight asynchronous transport for one mounted root.
use crate::{Error, Kind, Patch, Result, ScriptEngine, Session, Value};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::Duration,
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
#[derive(Debug)]
struct Event {
    name: &'static str,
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

struct Mirror {
    values: Rc<RefCell<Vec<Value>>>,
    revisions: Vec<u64>,
    changed: Vec<bool>,
}
impl Mirror {
    fn accept(&mut self, patch: Patch) {
        let mut values = self.values.borrow_mut();
        for (i, v) in patch.entries {
            values[i] = v;
            self.changed[i] = true;
        }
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
            return Err(Error::Busy);
        }
        Ok(self
            .changed
            .iter_mut()
            .enumerate()
            .filter_map(|(i, b)| {
                std::mem::take(b).then(|| (i, self.revisions[i], values[i].clone()))
            })
            .collect())
    }
    fn run(&mut self, s: &mut Session, events: Vec<Event>, stop: &AtomicBool) -> Reply {
        for event in events {
            if stop.load(Ordering::Acquire) {
                return Err(Error::Closed);
            }
            if !event.inputs.is_empty() {
                self.accept(s.flush_frame()?);
                let mut values = self.values.borrow_mut();
                for (i, revision, v) in event.inputs {
                    values[i] = v;
                    self.revisions[i] = revision;
                    self.changed[i] = false;
                }
            }
            s.enqueue(event.name, &event.args)?;
        }
        self.accept(s.flush_frame()?);
        self.output()
    }
}

/// UI-owned endpoint. Queue edits before the event that observed them.
pub struct Worker {
    tx: SyncSender<Vec<Event>>,
    rx: Receiver<Reply>,
    stop: Arc<AtomicBool>,
    interrupt: Arc<OnceLock<Interrupt>>,
    types: &'static [Kind],
    revisions: Vec<u64>,
    inputs: Vec<(usize, u64, Value)>,
    events: Vec<Event>,
    bytes: usize,
    busy: bool,
}
impl Worker {
    pub fn spawn(
        factory: impl FnOnce() -> Result<Box<dyn ScriptEngine>> + Send + 'static,
        source: &'static str,
        types: &'static [Kind],
        initial: Vec<Value>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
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
        let cancelled = stop.clone();
        std::thread::Builder::new()
            .name("ruvue-script".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                let send = |reply| {
                    if replies.send(reply).is_err() {
                        return false;
                    }
                    wake();
                    true
                };
                let run = || -> Result<()> {
                    let engine = factory()?;
                    if let Some(f) = engine.interrupt() {
                        let _ = handle.set(f);
                    }
                    if cancelled.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    let mut mirror = Mirror {
                        values: Rc::new(RefCell::new(initial)),
                        revisions: vec![0; types.len()],
                        changed: vec![false; types.len()],
                    };
                    let values = mirror.values.clone();
                    let (mut session, patch) = Session::mount(engine, source, types, move |i| {
                        Ok(values.borrow()[i].clone())
                    })?;
                    mirror.accept(patch);
                    if !send(Ok(mirror.output()?)) {
                        return Ok(());
                    }
                    while let Ok(batch) = requests.recv() {
                        if cancelled.load(Ordering::Acquire) {
                            break;
                        }
                        let out = mirror.run(&mut session, batch, &cancelled)?;
                        if !send(Ok(out)) {
                            break;
                        }
                    }
                    Ok(())
                };
                if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                    .unwrap_or_else(|_| Err(Error::Script("Script worker panicked".into())))
                {
                    send(Err(e));
                }
            })
            .map_err(|e| Error::Script(e.to_string()))?;
        Ok(Self {
            tx,
            rx,
            stop,
            interrupt,
            types,
            revisions: vec![0; types.len()],
            inputs: vec![],
            events: vec![],
            bytes: 0,
            busy: true,
        })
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
        self.inputs.push((i, *revision, v));
        Ok(())
    }
    pub fn push(&mut self, name: &'static str, args: Vec<Value>, policy: Policy) -> Result<()> {
        if self.stop.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        let cost = args.iter().map(size).sum::<usize>();
        if policy != Policy::Ordered
            && self.inputs.is_empty()
            && let Some(last) = self.events.last_mut()
            && last.name == name
            && last.policy == policy
        {
            if policy == Policy::Latest {
                let bytes = self.bytes - last.args.iter().map(size).sum::<usize>() + cost;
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
            name,
            args,
            inputs: std::mem::take(&mut self.inputs),
            policy,
        });
        Ok(())
    }
    pub fn submit(&mut self) -> Result<()> {
        if self.stop.load(Ordering::Acquire) {
            return Err(Error::Closed);
        }
        if !self.busy && !self.events.is_empty() {
            self.tx
                .try_send(std::mem::take(&mut self.events))
                .map_err(|_| Error::Closed)?;
            self.bytes = self.inputs.iter().map(|(_, _, v)| size(v) + 16).sum();
            self.busy = true;
        }
        Ok(())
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
    fn finish(&mut self, r: Reply) -> Reply {
        self.busy = false;
        let mut values = r?;
        values.retain(|(i, v, _)| self.revisions[*i] == *v);
        Ok(values)
    }
    pub fn cancel(&self) {
        if self.stop.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.tx.try_send(Vec::new());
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
